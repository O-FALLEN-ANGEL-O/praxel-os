// How windows, menus, messages and new apps come and go. What a thing does happens first. The picture of it follows, can
// be interrupted at any moment and holds nothing up. Every look has a way of its own: the --way-... in css/motion.css.
const root = document.documentElement;
/** Nothing moves: the owner or the device wants it calm, or nobody is looking. */
export const still = () => root.dataset.motion === 'off' || document.hidden || matchMedia('(prefers-reduced-motion:reduce)').matches;
const phone = () => matchMedia('(max-width:819px),(max-height:500px)').matches, OUT = 'cubic-bezier(.2,.8,.2,1)';
/** What the look says about moving. */
function look() {
  const c = getComputedStyle(root), v = (k) => c.getPropertyValue(`--way-${k}`).trim(), n = (k) => parseFloat(v(k)) || 0;
  return { kind: v('kind'), gone: v('gone'), in: n('in'), out: n('out'), fit: n('fit'), turn: n('turn'), size: n('size'), far: n('far'), fade: n('fade'), narrow: n('narrow'), ease: v('ease') || 'ease-out', off: v('off') || 'ease-in' };
}
/** Rectangles are counted in the pixels of a style sheet: the page may be enlarged (js/zoom.js). */
export const unit = () => root.getBoundingClientRect().width / root.offsetWidth || 1;
export const box = (r) => { const k = unit(); return { x: r.left / k, y: r.top / k, w: r.width / k, h: r.height / k }; };
/** Its own place, whatever moves it just now. */
export function placeOf(el) { if (!el.classList.contains('way')) return box(el.getBoundingClientRect()); el.classList.add('stands'); const r = box(el.getBoundingClientRect()); el.classList.remove('stands'); return r; }
const REST = { translate: '0px 0px', scale: '1 1', rotate: '0deg', opacity: 1 }, middle = (r) => [r.x + r.w / 2, r.y + r.h / 2];
/** What makes `el`, whose place is r, look as if it stood at v. A window stands where its transform puts it, so that is taken along. */
export function seen(el, r, v, turn = 0) {
  const s = [v.w / r.w, v.h / r.h], o = [el.offsetLeft + el.offsetWidth / 2, el.offsetTop + el.offsetHeight / 2], a = (turn * Math.PI) / 180;
  const x = s[0] * (r.x + r.w / 2 - o[0]), y = s[1] * (r.y + r.h / 2 - o[1]);
  return { translate: `${v.x + v.w / 2 - o[0] - (x * Math.cos(a) - y * Math.sin(a))}px ${v.y + v.h / 2 - o[1] - (x * Math.sin(a) + y * Math.cos(a))}px`, scale: `${s[0]} ${s[1]}`, rotate: `${turn}deg` };
}
/** Between its own place r and the icon t: how small and how near to it, as the look has it. */
function near(r, t, l) {
  const s = Math.max(l.size, t ? Math.min(1, t.w / r.w) : .6), c = middle(r), to = t ? middle(t) : c, m = c.map((v, i) => v + (to[i] - v) * l.far);
  return { x: m[0] - (r.w * s) / 2, y: m[1] - (r.h * s) / 2, w: r.w * s, h: r.h * s };
}

// ---- One picture at a time for each thing ----
const busy = new WeakMap();
export function run(el, frames, ms, easing, end) {
  const a = el.animate(frames, { duration: ms, easing, fill: 'both' }), m = { a, end }, t0 = performance.now();
  m.stop = () => { if (busy.get(el) !== m) return; busy.delete(el); clearTimeout(m.t); end?.(); a.cancel(); if (!el.style.scale) el.classList.remove('way'); };
  // For a picture that never runs. One that starts late, because the page has much to draw, gets its time.
  const look1 = () => { if (!document.hidden && performance.now() - t0 < ms + 1500 && (a.currentTime || 0) < ms) m.t = setTimeout(look1, 60); else m.stop(); };
  a.onfinish = m.stop; m.t = setTimeout(look1, ms + 60); busy.set(el, m); el.classList.add('way');
}
/** Ends what `el` is just doing, without its end. Answers how it looks at this moment, so that the next picture starts there. */
export function halt(el) {
  const m = busy.get(el); if (!m && !el.style.scale) return null;
  const { translate, scale, rotate, opacity } = getComputedStyle(el), now = Object.fromEntries(Object.entries({ translate, scale, rotate, opacity }).map(([k, v]) => [k, v === 'none' ? REST[k] : v]));
  if (m) { busy.delete(el); clearTimeout(m.t); m.a.onfinish = null; m.a.cancel(); el.inert = false; }
  el.style.translate = el.style.scale = ''; el.classList.remove('way', 'going'); return now;
}
/** It stands still at its own place, now. */
export const stand = (el) => busy.get(el)?.stop();
const bar = (el, r) => ({ ...r, h: el.querySelector('.tb')?.offsetHeight || 24 });
/** Only the title bar travels, as on the first desktops. */
function strip(a, b, ms) {
  const e = document.createElement('i'); e.className = 'strip'; e.style.width = `${a.w}px`; e.style.height = `${a.h}px`; document.body.append(e);
  const at = (r) => ({ translate: `${r.x}px ${r.y}px`, scale: `${r.w / a.w} ${r.h / a.h}` }), end = () => e.remove();
  e.animate([at(a), at(b)], { duration: ms, easing: 'linear', fill: 'both' }).onfinish = end; setTimeout(end, ms + 400);
}
/** It comes. `from`: the rectangle of the icon it was asked for with, or null. o.whole: from there in its own size. */
export function arrive(el, from, o = {}) {
  const was = halt(el); if (still() || !el.isConnected) return;
  const l = look(), r = placeOf(el), t = from && box(from); if (!r.w || !r.h) return;
  if (phone()) return run(el, [was || seen(el, r, { ...r, y: t ? Math.max(r.y + r.h * .2, t.y) : r.y + r.h * .5 }), REST], 230, l.ease);
  if (l.kind === 'strip' && !o.whole) { const b = bar(el, r); strip(t || { x: r.x + r.w * .3, y: r.y + r.h * .4, w: r.w * .4, h: b.h }, b, l.in); return run(el, [{ opacity: 0 }, { opacity: 0 }], l.in, 'linear'); }
  const v = o.whole ? t : near(r, t, l), side = middle(r)[0] < middle(v)[0] ? 1 : -1;
  run(el, [was || { ...seen(el, r, v, l.turn * side), opacity: l.fade ? 0 : 1 }, ...(l.fade ? [{ opacity: 1, offset: l.fade }] : []), REST], l.in, l.ease);
}
/** It goes, and `done` runs when it is out of sight. Nothing can be pressed in it any more from now on.
    `to`: the rectangle of the button it goes into. null: it is closed. */
export function leave(el, to, done, o = {}) {
  if (still() || !el.isConnected) { halt(el); return done?.(); }
  const c = box(el.getBoundingClientRect()), was = halt(el), l = look(), r = placeOf(el), t = to && box(to), H = innerHeight / unit(); if (!r.w || !r.h) return done?.();
  const go = (frames, ms, ease) => { el.inert = true; el.classList.add('going'); run(el, [was || REST, ...frames], ms, ease, () => { done?.(); el.inert = false; el.classList.remove('going'); }); };
  if (phone()) return go([seen(el, r, { ...c, y: H })], 200, l.off);
  if (l.kind === 'strip' && !o.whole) { if (t) strip(bar(el, c), t, l.out); return done?.(); }
  const side = middle(c)[0] < innerWidth / unit() / 2 ? 1 : -1;
  if (o.whole) return go([seen(el, r, t, l.turn * side)], l.out, l.off);
  if (!t && l.gone === 'pull') return go([seen(el, r, { ...c, x: c.x - side * 24, y: H + 24 }, l.turn * side)], l.out * 1.3, l.off); // a sheet pulled off the desk
  if (!t) return go([{ ...seen(el, r, { x: c.x + c.w * .03, y: c.y + c.h * .03, w: c.w * .94, h: c.h * .94 }), opacity: 0 }], l.out * .8, l.off);
  const v = near(r, t, { ...l, far: 1 }), mid = l.narrow && { x: v.x + (c.x - v.x) * .42 + c.w * .3 * l.narrow, y: v.y + (c.y - v.y) * .5, w: c.w * (.5 - .3 * l.narrow), h: c.h * .62 };
  go([mid && { ...seen(el, r, mid), offset: .55 }, l.fade && { opacity: 1, offset: 1 - l.fade }, { ...seen(el, r, v, -l.turn * side), opacity: l.fade ? 0 : 1 }].filter(Boolean), l.out, l.off);
}
/** `change` gives it another place or size at once. Then the frame travels there from where it was. */
export function glide(el, change) {
  if (still()) { halt(el); change(); return; }
  const a = box(el.getBoundingClientRect()); halt(el); change();
  const l = look(), r = placeOf(el); if (!l.fit || !r.w || !a.w || Math.abs(a.x - r.x) + Math.abs(a.y - r.y) + Math.abs(a.w - r.w) + Math.abs(a.h - r.h) < 3) return;
  if (l.kind === 'strip') return strip(bar(el, a), bar(el, r), l.fit);
  run(el, [seen(el, r, a), REST], l.fit, l.ease);
}
/** Puts a window somewhere else, smaller, and leaves it there (js/overview.js). fresh: it was not on the screen. now: without the way there. */
export function shrink(el, v, { fresh, now } = {}) {
  const was = halt(el), to = { ...REST, ...seen(el, placeOf(el), v) }, l = look(); el.style.translate = to.translate; el.style.scale = to.scale; el.classList.add('way');
  if (!now && !still() && l.kind !== 'strip') run(el, [was || (fresh ? { ...to, opacity: 0 } : REST), to], l.in, l.ease);
}
/** And from there back to its own place. */
export function settle(el) { const was = halt(el), l = look(); if (was && !still() && l.kind !== 'strip') run(el, [was, REST], l.in, l.ease); }
/** A button on the shelf takes something: a small nod towards the edge. */
export function nod(b, wait = 0) {
  if (still() || !b) return; const p = root.dataset.dock, by = p === 'left' ? '-3px 0' : p === 'right' ? '3px 0' : '0 3px';
  b.animate({ translate: ['0 0', by, '0 0'] }, { duration: 190, delay: wait, easing: 'ease-out' });
}

// ---- Menus, dialogs, messages ----
/** What stays in `list` makes room, or closes the gap, instead of jumping. */
export function flow(list, change, ms = 160) {
  if (still() || !list) return change();
  const was = [...list.children].map((e) => [e, e.getBoundingClientRect()]), k = unit(); change();
  for (const [e, a] of was) { // added on top of whatever moves it already
    const b = e.isConnected && a.width && e.getBoundingClientRect(), x = (a.left - b.left) / k, y = (a.top - b.top) / k;
    if (b.width && Math.abs(x) + Math.abs(y) > 1) e.animate({ translate: [`${x}px ${y}px`, '0px 0px'] }, { duration: ms, easing: OUT, composite: 'add' });
  }
}
/** A message comes in, and those before it make room. */
export function joins(list, el) { flow(list, () => list.append(el)); if (!still()) el.animate({ opacity: [0, 1], translate: ['0px 16px', '0px 0px'] }, { duration: 170, easing: OUT }); }
/** It goes, and the others close the gap at once. Its place is free from now on, and nothing in it can be pressed. */
export function quits(el) {
  const list = el.parentElement; if (el.classList.contains('quits')) return; if (still() || !list) return el.remove();
  const a = el.getBoundingClientRect(), k = unit(); el.inert = true; el.classList.add('quits'); el.style.width = `${a.width / k}px`;
  flow({ children: [...list.children].filter((e) => e !== el) }, () => { el.style.position = 'absolute'; });
  const b = el.getBoundingClientRect(), x = (a.left - b.left) / k, y = (a.top - b.top) / k; el.style.translate = `${x}px ${y}px`;
  el.animate({ opacity: [1, 0], translate: [`${x}px ${y}px`, `${x}px ${y + 10}px`] }, { duration: 130, easing: 'ease-in', fill: 'forwards' }); setTimeout(() => el.remove(), 130);
}
/** A menu comes out of what asked for it: `by` pixels from above, or from below. It goes back there by itself (css/motion.css). */
export function slides(m, by) {
  m.style.setProperty('--from', `0 ${by}px`); if (still() || !look().in) return;
  m.animate({ opacity: [0, 1], translate: [`0px ${by}px`, '0px 0px'] }, { duration: parseFloat(getComputedStyle(root).getPropertyValue('--way-menu')) || 1, easing: OUT });
}
// The menus of the bar at the top stay in the page. Out of reach is what has closed, not only what is out of sight.
addEventListener('beforetoggle', (e) => { if (e.newState === 'open' && e.target.matches?.('.mbm')) e.target.inert = false; }, true);
addEventListener('toggle', (e) => { if (e.newState === 'closed' && e.target.matches?.('.mbm')) e.target.inert = true; }, true);
/** What was closed is taken away when it is out of sight. */
export function gone(el) { if (still()) return el.remove(); el.inert = true; setTimeout(() => el.remove(), 210); }
/** A short step from the middle of the screen towards what was pressed for a dialog. */
export function towards(far = 22) {
  const r = asked(true); if (!r) return `0 ${far / 2}px`;
  const x = r.left + r.width / 2 - innerWidth / 2, y = r.top + r.height / 2 - innerHeight / 2, k = Math.min(1, far / (Math.hypot(x, y) || 1)); return `${Math.round(x * k)}px ${Math.round(y * k)}px`;
}

// ---- Where things are asked for ----
let hand = null;
const press = (e) => { if (!e) return; const b = e.closest?.('.app,#dock [data-app],#spot li'), r = (b?.querySelector('.art') || e.closest?.('button,a,li') || e).getBoundingClientRect?.(); hand = r?.width ? { r, icon: !!b, t: performance.now() } : null; };
addEventListener('click', (e) => press(e.target), true);
addEventListener('keydown', (e) => { if (e.key === 'Enter' && e.target.closest?.('#spot')) press(document.querySelector('#spot li[aria-selected=true]')); }, true);
/** The icon that was pressed a moment ago. any: whatever it was that was pressed. */
export const asked = (any) => (hand && (any || hand.icon) && performance.now() - hand.t < 1500 ? hand.r : null);

// ---- Apps that are being installed ----
/** What the log of each install has said so far, by app. */
const work = new Map(), PART = /^\s*(?:Image )?(\S+) (Pulling fs layer|Pulling|Waiting|Downloading|Verifying Checksum|Download complete|Extracting|Pull complete|Already exists|Pulled|Skipped)\b/, BOX = /^\s*Container (\S+)\s+(\w+)/;
function hear(w, l) {
  if (l.startsWith('$ ')) { w.up = / up -d\b/.test(l); return; } // the two things docker is asked for, one after the other
  const p = PART.exec(l), b = BOX.exec(l);
  if (p) w.parts.set(p[1], w.parts.get(p[1]) || ['Pull complete', 'Already exists', 'Pulled', 'Skipped'].includes(p[2]));
  else if (b) { w.up = true; w.boxes.set(b[1], w.boxes.get(b[1]) || ['Started', 'Healthy', 'Running'].includes(b[2])); } else if (w.up && !w.boxes.size && /\bBuilding\b|^#\d+ /.test(l)) w.builds = true;
}
/** How far an install is: { step, of, words, short, level }. bad: it did not work. null: nothing is being installed there. */
export function progress(id) {
  const w = work.get(id); if (!w) return null; if (w.bad) return { step: 0, of: 0, words: 'It was not installed', short: 'Not installed', level: 0, bad: true, job: w.job };
  const done = (m) => [...m.values()].filter(Boolean).length, n = w.parts.size, d = done(w.parts), s = done(w.boxes), of = n + Math.max(1, w.boxes.size) + 1, step = (w.up ? n : d) + s;
  w.level = w.good ? 1 : Math.max(w.level, step / of); // parts are named while others come in already, and what is filled stays filled. The last step is that the job says it is done
  return { step, of, level: w.level, job: w.job, ...(w.up ? (w.builds && !s && !w.boxes.size ? { words: 'Building it', short: 'Building' } : { words: 'Starting', short: 'Starting' }) : n ? { words: `Loading the parts, ${d} of ${n}`, short: `Loading ${d} of ${n}` } : { words: 'Asking for the parts', short: 'Loading' }) };
}
const icons = (id) => document.querySelectorAll(`:is(.app[data-id="app-${CSS.escape(id)}"],#dock [data-app="app-${CSS.escape(id)}"],[data-comes="${CSS.escape(id)}"])`);
/** Dresses whatever holds the icon of an app that is being installed: pale, with colour that rises as far as the work is, and the step in place of its name. */
export function filling(b, id) {
  const p = id && progress(id), art = b.querySelector('.art:not(.full)'), name = b.querySelector('.name'); if (!art) return b;
  if (!p) { if (art.classList.contains('comes')) { art.classList.remove('comes', 'flaw'); art.querySelector('.full')?.remove(); if (name?.dataset.name) { name.textContent = name.dataset.name; b.removeAttribute('aria-label'); b.title = ''; } } return b; }
  art.classList.remove('off'); art.classList.add('comes'); art.classList.toggle('flaw', !!p.bad); art.style.setProperty('--level', p.level);
  if (!p.bad && !art.querySelector('.full')) { const f = art.cloneNode(true); f.classList.remove('comes'); f.classList.add('full'); f.removeAttribute('style'); f.ariaHidden = 'true'; art.append(f); }
  if (name) { name.dataset.name ||= name.textContent; name.classList.remove('stopped'); if (name.textContent !== p.short) name.textContent = p.short; b.querySelector('.sr')?.remove(); b.setAttribute('aria-label', `${name.dataset.name}: ${p.words}`); b.title = `${name.dataset.name}: ${p.words}`; }
  return b;
}
const tell = (id) => { icons(id).forEach((b) => filling(b, id)); document.dispatchEvent(new CustomEvent('progress', { detail: id })); };
/** Called with every new list of jobs, the newest first. get(path) asks the server, over() looks at the list again.
    runs(id): it works, whatever the last install said. Somebody has helped it in another way. */
export function watchWork(jobs, get, over, runs) {
  const newest = new Map(); for (const j of jobs) if (j.app && !newest.has(j.app)) newest.set(j.app, j);
  for (const id of [...work.keys()]) if (!/^Install /.test(newest.get(id)?.title)) { work.delete(id); tell(id); }
  for (const [id, j] of newest) {
    if (!/^Install /.test(j.title)) continue; const w = work.get(id);
    if (j.status === 'running') { if (w?.job !== j.id) { const n = { job: j.id, next: 0, parts: new Map(), boxes: new Map(), level: 0 }; work.set(id, n); follow(id, n, get, over); } } else if (j.status !== 'done') { const fine = runs(id); if (fine ? w : !w?.bad) { if (fine) work.delete(id); else work.set(id, { bad: true, job: j.id }); tell(id); } } else if (w) { work.delete(id); landed.set(id, performance.now()); tell(id); }
  }
}
async function follow(id, w, get, over) {
  while (work.get(id) === w && !w.over) {
    if (!document.hidden) try { const j = await get(`jobs/${w.job}?from=${w.next}`); w.next = j.next; for (const l of j.lines) hear(w, l); w.over = j.status !== 'running'; w.good = j.status === 'done'; tell(id); if (w.over) return over(); } catch { /* once more in a moment */ }
    await new Promise((f) => setTimeout(f, 800));
  }
}
/** Apps that were installed a moment ago. */
const landed = new Map();
/** The desktop is drawn again after this event. What went is taken off, what stays closes the gap, and a new app that is ready is put down like a stamp. */
document.addEventListener('apps', () => {
  if (still()) { landed.clear(); return; }
  const all = () => [...document.querySelectorAll('#home .app')].filter((e) => e.getClientRects().length), was = new Map(all().map((e) => [e.dataset.id, [e, e.getBoundingClientRect()]])), k = unit();
  queueMicrotask(() => {
    const now = new Map(all().map((e) => [e.dataset.id, e])); if (!was.size || document.body.classList.contains('app-open') && phone()) return landed.clear();
    for (const [id, [e, a]] of was) {
      const n = now.get(id); if (n === e) continue;
      if (n) { const b = n.getBoundingClientRect(), x = (a.left - b.left) / k, y = (a.top - b.top) / k; if (Math.abs(x) + Math.abs(y) > 1) n.animate({ translate: [`${x}px ${y}px`, '0px 0px'] }, { duration: 200, easing: OUT }); } else if (id.startsWith('app-')) peel(e, a, k);
    }
    for (const [id, t] of landed) { landed.delete(id); if (performance.now() - t < 4000) for (const b of icons(id)) b.querySelector('.art')?.animate([{ scale: 1.25, translate: '0 -8px' }, { scale: .9, translate: '0 0', offset: .5 }, { scale: 1.03, offset: .75 }, { scale: 1 }], { duration: 340, easing: 'ease-out' }); }
  });
});
/** An icon that is taken off the desktop. */
function peel(e, a, k) {
  e.className += ' off1'; e.inert = true; e.ariaHidden = 'true'; e.removeAttribute('data-id'); Object.assign(e.style, { position: 'fixed', left: `${a.left / k}px`, top: `${a.top / k}px`, width: `${a.width / k}px`, margin: 0 }); document.getElementById('home').append(e);
  e.animate({ translate: ['0 0', '14px -26px'], rotate: ['0deg', '9deg'], opacity: [1, 1, 0] }, { duration: 260, easing: 'ease-in', fill: 'forwards' }); setTimeout(() => e.remove(), 260);
}
