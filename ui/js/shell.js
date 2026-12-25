// The desktop on computers and tablets, the home screen on phones. Same apps, same windows.
import { h, fill, icon, tile, thing, api, q, toast, oops, dialog, confirm, btn, menu, onMenu, isPhone, ago, seg, dropKey, moved, lift, shut } from './core.js';
import { fit as pageFit, fitAll } from './pages.js';
import { prefs, save, flush, hear, unsaved, setStyle, themes, PAINTS, COLOURS, STYLES } from './prefs.js';
import { OS, osOf } from './themes.js';
import { board, drawWidgets, gallery } from './widgets.js';
import { sheet } from './faces.js';
import { editLook, editLink, swatches, redrawScene, wearOS, osCards } from './look.js';
import { forDesk, catchFiles, chooseIcons, launcher } from './packs.js';
import { allApps, opened } from './allapps.js';
import { menubar } from './topbar.js';
import { tone } from './wall.js';
import { zoom } from './zoom.js';
import { clock, bigTime, longDay, format } from './clock.js';
import { me, guest, whoAmI, face } from './me.js';
import { hideKey } from './key.js';
import { lock, locked } from './door.js';
import { touched, quiet } from './tabs.js';
import { away as goAway, onStage } from './stage.js';
import { arrive, leave, glide, nod, stand, still, asked, watchWork, filling } from './motion.js';
import { overview, lookAgain, endOverview } from './overview.js';

export const S = { apps: [], alerts: [], jobs: [], metrics: null, off: false, info: {}, sites: {}, addons: [], fleet: [], hosts: [], inbox: [], net: [] };
/** What this server is. It gets another address when Tailscale comes, so whoever needs those asks again. */
/** A page of the project this release came from, such as a guide. A build of your own knows none. */
export const project = (path) => { const m = /^https:\/\/github\.com\/[^/]+\/[^/]+(?=\/releases\/)/.exec(S.info.installer || ''); return m && `${m[0]}/${path}`; };
export const facts = async () => { S.info = await api('info'); drawWidgets('metrics'); return S.info; };
const REG = new Map();
/** Add a built-in app: { id, name, icon, w, h, multi, words, guests, render(ctx) }. The shell needs no other change. guests: people who only have some of the apps may have this one too. */
export const register = (m) => REG.set(m.id, m);
const root = document.getElementById('root');
let home, dock, bar, wins, z = 10, active = null;
const open = [];

// ---- What can be opened ----
export function catalogue() {
  const all = [
    ...[...REG.values()].filter((a) => !guest() || a.guests),
    ...S.apps.filter((a) => a.port || a.url).map((a) => ({ id: `app-${a.id}`, name: a.name, icon: a.icon, colors: a.colors, like: a.like, docker: a })),
    ...S.addons.filter((a) => a.installed).map((a) => ({ id: `plugin-${a.id}`, name: a.name, icon: a.icon, colors: a.colors, w: 900, h: 620, addon: a, words: a.about, render: (ctx) => frame(ctx, a) })),
    ...prefs.links.map((l) => ({ ...l, link: l })),
  ].map((a) => ({ ...a, ...prefs.look[a.id] }));
  // What is yours comes first, the tools after it, until you put them in your own order.
  const at = (a) => { const i = prefs.order.indexOf(a.id); return i >= 0 ? i : a.id === 'start' && prefs.steps.on ? -1 : a.docker ? 1000 : a.link ? 1001 : a.addon ? 1002 : 1003; };
  return all.sort((a, b) => at(a) - at(b));
}
/** An add-on runs in its own closed frame: it cannot read this page, your session or the network. */
async function frame(ctx, a) {
  ctx.body.style.overflow = 'hidden';
  try {
    const pass = async (was) => (await api(`plugins/${a.id}`, was ? { body: { was } } : { method: 'POST' })).src; let at = await pass(); const f = h('iframe', { src: at, sandbox: 'allow-scripts allow-forms allow-pointer-lock', allow: 'autoplay; fullscreen', title: a.name, style: { flex: 1, border: 0, width: '100%', background: 'var(--surface-1)' } });
    const look = () => { const c = getComputedStyle(document.documentElement), theme = Object.fromEntries(['--bg', '--surface-1', '--surface-2', '--surface-3', '--well', '--text', '--muted', '--border', '--line', '--edge', '--fill', '--fill-2', '--accent', '--on-accent', '--accent-text', '--paint', '--on-paint', '--focus', '--danger', '--success', '--warning', '--font', '--plate', '--r-btn', '--r-input', '--r-item', '--btn', '--btn-line', '--shade-btn', '--fine', '--seg', '--raise', '--sink'].map((k) => [k, c.getPropertyValue(k).trim()])); const name = document.documentElement.dataset.theme; f.contentWindow?.postMessage({ theme, name, light: name === 'paper', os: document.documentElement.dataset.os || '' }, '*'); };
    const hear = (e) => { if (e.source !== f.contentWindow) return; if (e.data?.praxel === 'ready') look(); if (e.data?.praxel === 'here' && document.activeElement === f) touched(); };
    const back = async () => { try { const now = await pass(at); if (now !== at) f.src = at = now; } catch { /* it says so itself */ } }; // its pass slept while the door was closed
    addEventListener('message', hear); document.addEventListener('prefs', look); document.addEventListener('signed-in', back);
    ctx.onClose(() => { removeEventListener('message', hear); document.removeEventListener('prefs', look); document.removeEventListener('signed-in', back); });
    ctx.body.append(f);
  } catch (e) { fill(ctx.body, h('div', { class: 'empty' }, thing('broken'), h('h2', {}, 'This add-on did not open'), h('p', {}, e.message))); }
}
let seenAddons = '[]';
export async function refreshAddons(l) { if (guest()) return; try { S.addons = (await l) || (await api('plugins')); const now = JSON.stringify(S.addons.filter((a) => a.installed)); if (now === seenAddons) return; seenAddons = now; redraw(); } catch { /* the store shows why */ } }
const find = (id) => catalogue().find((a) => a.id === id);
export function appUrl(a) {
  if (a.url) return a.url;
  const host = a.bind === '127.0.0.1' ? location.hostname : a.bind === '0.0.0.0' ? location.hostname : a.bind;
  return `http://${host.includes(':') ? `[${host}]` : host}:${a.port}`;
}
export function launch(id, payload) {
  const a = find(id);
  if (!a) return toast('That app is not available', { bad: true });
  document.getElementById('pad')?.shut(); opened(id);
  if (a.link) return window.open(a.url, '_blank', 'noopener');
  if (a.docker) {
    const off = a.docker.state !== 'running' && a.docker.state !== 'partial', here = ['localhost', '127.0.0.1'].includes(location.hostname), near = !a.docker.url && a.docker.bind === '127.0.0.1' && !here;
    if (guest() && (off || near)) return toast(off ? `${a.name} is not running. Ask whoever looks after this server` : `${a.name} has no address you can reach yet. Ask whoever looks after this server`, { bad: true });
    if (off || near) return openWin(REG.get('store'), { app: a.docker.id });
    return window.open(appUrl(a.docker), '_blank', 'noopener');
  }
  return openWin(a, payload);
}

// ---- Windows ----
const KEY = 'praxel-windows';
const places = (() => { try { return JSON.parse(localStorage.getItem(KEY)) || {}; } catch { return {}; } })();
const taskbar = () => prefs.style === 'taskbar' && !isPhone();
/** A shelf that is a whole edge of the screen, not a board hanging there. */
const full = () => prefs.os === 'ubuntu' && prefs.dock.pos !== 'bottom' && !taskbar();
function area() {
  if (taskbar()) { const z = zoom(), W = innerWidth / z, H = innerHeight / z; return { x: 0, y: 0, w: W, h: bar.offsetTop, W, H }; }
  const top = bar.offsetHeight, d = prefs.dock, s = d.hide ? 0 : dock.offsetWidth && (d.pos === 'bottom' ? dock.offsetHeight + 16 : dock.offsetWidth + (full() ? 0 : 8));
  const z = zoom(), W = innerWidth / z, H = innerHeight / z;
  return { x: d.pos === 'left' ? s : 0, y: top, w: W - (d.pos === 'bottom' ? 0 : s), h: H - top - (d.pos === 'bottom' ? s : 0), W, H };
}
function place(w, r) {
  Object.assign(w.r, r);
  Object.assign(w.el.style, { width: `${w.r.w}px`, height: `${w.r.h}px`, transform: `translate(${w.r.x}px,${w.r.y}px)` });
}
/** Keep a window's title bar reachable whatever the screen size. */
function fit(w) {
  const a = area();
  if (w.max) return place(w, snapRect('max'));
  const W = Math.min(w.r.w, a.w - 8), H = Math.min(w.r.h, a.h - 8);
  // The folder tab sits at the left, so that is the part that has to stay on the screen.
  const lead = prefs.frame === 'tab' ? Math.max(0, w.el.firstChild.offsetWidth - 110) : W - 130;
  place(w, { w: W, h: H, x: Math.max(a.x - lead, Math.min(w.r.x, a.x + a.w - 120)), y: Math.max(a.y, Math.min(w.r.y, a.H - 60)) });
}
function snapRect(k) {
  const a = area(), hw = a.w / 2, hh = a.h / 2;
  return { max: { x: a.x, y: a.y, w: a.w, h: taskbar() ? a.h : a.H - a.y - (prefs.dock.pos === 'bottom' && !prefs.dock.hide ? a.H - a.y - a.h : 0) }, left: { x: a.x, y: a.y, w: hw, h: a.h }, right: { x: a.x + hw, y: a.y, w: hw, h: a.h },
    tl: { x: a.x, y: a.y, w: hw, h: hh }, tr: { x: a.x + hw, y: a.y, w: hw, h: hh }, bl: { x: a.x, y: a.y + hh, w: hw, h: hh }, br: { x: a.x + hw, y: a.y + hh, w: hw, h: hh } }[k];
}
/** at once: without the frame travelling there, such as a window that opens in full size. */
function snap(w, k, now) {
  if (!now && !w.min) { endOverview(); return glide(w.el, () => snap(w, k, true)); }
  if (!w.back) w.back = { ...w.r };
  w.max = k === 'max'; w.el.classList.toggle('max', w.max); place(w, snapRect(k)); remember(w); signs(w);
}
function unsnap(w, now) {
  if (!now && !w.min) { endOverview(); return glide(w.el, () => unsnap(w, true)); }
  w.max = false; w.el.classList.remove('max'); if (w.back) place(w, w.back); w.back = null; remember(w); signs(w);
}
/** The signs on the window buttons belong to the look. */
function signs(w) {
  const up = prefs.ctl === 'line', put = (b, name, label) => { if (b.dataset.i !== name) { b.dataset.i = name; fill(b, icon(name)); } if (label) { b.title = label; b.setAttribute('aria-label', label); } }, [m, z, c] = ['.m', '.z', '.c'].map((k) => w.el.querySelector(`.ctl ${k}`));
  put(m, up ? 'chevron-down' : 'minus'); put(z, up ? 'chevron-right' : w.back && prefs.os ? 'copy' : 'square', w.back ? 'Back to its size' : 'Full size'); put(c, 'x'); // a chevron to the right, turned up by the style sheet
}
const SNAPS = [['Half and half', [['left', 'Left half', 'left:0;top:0;width:50%;height:100%'], ['right', 'Right half', 'left:50%;top:0;width:50%;height:100%']]], ['Quarters', [['tl', 'Upper left', 'left:0;top:0;width:50%;height:50%'], ['tr', 'Upper right', 'left:50%;top:0;width:50%;height:50%'], ['bl', 'Lower left', 'left:0;top:50%;width:50%;height:50%'], ['br', 'Lower right', 'left:50%;top:50%;width:50%;height:50%']]], ['Everything', [['max', 'Full size', 'left:0;top:0;width:100%;height:100%']]]];
/** Places for a window, to point at: opens when the pointer rests on the full-size button. */
function places1(w, b) {
  let gone; const m = menu(null, b, h('div', { class: 'snaps', role: 'group', 'aria-label': 'Place this window' }, SNAPS.map(([n, l]) => h('div', { title: n }, l.map(([k, name, at]) => h('button', { type: 'button', 'aria-label': name, style: at, onclick: () => { m.hidePopover(); snap(w, k); } }))))));
  m.classList.add('snapbox'); for (const e of [m, b]) { e.addEventListener('pointerleave', () => { gone = setTimeout(() => m.isConnected && m.hidePopover(), 320); }); e.addEventListener('pointerenter', () => clearTimeout(gone)); }
}
function remember(w) { places[w.app.id] = { ...(w.back || w.r), max: w.max }; try { localStorage.setItem(KEY, JSON.stringify(places)); } catch { /* private mode */ } }

/** The whole window on the screen, clear of the dock. */
function inside(w) {
  const a = area(), W = Math.min(w.r.w, a.w - 12), H = Math.min(w.r.h, a.h - 12), to = (v, lo, hi) => Math.max(lo, Math.min(v, hi));
  Object.assign(w.r, { w: W, h: H, x: to(w.r.x, a.x + 6, a.x + a.w - W - 6), y: to(w.r.y, a.y + 6, a.y + a.h - H - 6) });
}
export function openWin(app, payload) {
  endOverview();
  const old = !app.multi && open.find((w) => w.app.id === app.id);
  if (old) { focus(old); if (payload) old.ctx.onpayload?.(payload); return old; }
  const n = open.length % 7, a = area(), saved = places[app.id];
  const big = Math.max(1, Math.min(1.35, a.w / 1440, a.h / 800)); // a larger screen gets a larger window
  const w = { app, r: { w: Math.round((app.w || 860) * big), h: Math.min(Math.round((app.h || 580) * big), a.h - 16), x: 0, y: 0 }, timers: [], max: false, back: null, closers: [] };
  Object.assign(w.r, { x: a.x + (a.w - w.r.w) / 2 + n * 24, y: a.y + Math.max(8, (a.h - w.r.h) / 2.6) + n * 22 });
  w.r.y = Math.max(a.y, Math.min(w.r.y, a.y + a.h - w.r.h - 6));
  if (saved && !open.some((x) => x.app.id === app.id)) Object.assign(w.r, { x: saved.x, y: saved.y, w: saved.w, h: saved.h });
  const title = h('div', { class: 'title cut' }, app.name), body = h('div', { class: 'body' });
  const ctl = (cls, label, fn) => h('button', { type: 'button', class: cls, 'aria-label': label, title: label, onclick: fn }); let rest;
  const tb = h('div', { class: 'tb' }, h('button', { type: 'button', class: 'back', 'aria-label': 'Back', onclick: () => history.back() }, icon('chevron-left')), tile(app), title,
    h('div', { class: 'ctl' }, ctl('m', 'Minimize', () => minimize(w)), ctl('z', 'Full size', () => { clearTimeout(rest); if (w.back) unsnap(w); else snap(w, 'max'); }), ctl('c', 'Close', () => close(w))));
  w.el = h('section', { class: 'win', 'aria-label': app.name, onpointerdown: () => focus(w) }, tb, body, ['n', 's', 'e', 'w', 'ne', 'nw', 'se', 'sw'].map((d) => h('div', { class: `rz ${d}`, onpointerdown: (e) => resize(w, d, e) })));
  signs(w); const full1 = tb.querySelector('.z'); full1.addEventListener('contextmenu', (e) => { e.preventDefault(); places1(w, full1); });
  full1.addEventListener('pointerenter', (e) => { clearTimeout(rest); if (e.pointerType === 'mouse' && prefs.ctl === 'flat') rest = setTimeout(() => places1(w, full1), 520); }); full1.addEventListener('pointerleave', () => clearTimeout(rest));
  tb.addEventListener('pointerdown', (e) => drag(w, e));
  tb.addEventListener('dblclick', (e) => { if (!e.target.closest('button') && !isPhone()) (w.back ? unsnap(w) : snap(w, 'max')); });
  w.ctx = {
    body, payload, el: w.el, setTitle: (t) => { title.textContent = t; w.el.setAttribute('aria-label', t); }, close: () => close(w, true),
    onClose: (f) => w.closers.push(f), guard: null, onfocus: null,
    /** Repeat while this window is open and visible. */
    every(ms, fn) { const run = () => { if (!document.hidden && !locked() && !w.min && w.el.isConnected) fn(); }; run(); w.timers.push(setInterval(run, ms)); },
  };
  open.push(w); wins.append(w.el); if (!isPhone()) { inside(w); fit(w); }
  if (saved?.max) snap(w, 'max', true);
  focus(w);
  if (isPhone()) history.pushState({ win: 1 }, '');
  fitAll(body);
  try { app.render(w.ctx); } catch (e) { console.error(e); fill(body, h('div', { class: 'empty' }, thing('broken'), h('h2', {}, `${app.name} stopped working`), h('p', {}, `Close it and open it again. If it keeps happening, this helps to find out why: ${e.message}`))); }
  arrive(w.el, asked() || shelved(w)?.getBoundingClientRect()); // it is there and works. How it came is only the picture of it
  return w;
}
/** The icon on the shelf that stands for a window. */
const shelved = (w) => { const b = dock?.querySelector(`[data-app="${CSS.escape(w.app.id)}"]`), i = b?.querySelector('.art'); return i?.getClientRects().length ? i : null; };
function focus(w) {
  const back = w.min, was = active;
  if (active !== w) { w.el.style.zIndex = ++z; }
  w.min = false; w.el.hidden = false; active = w;
  open.forEach((x) => x.el.classList.toggle('active', x === w));
  document.body.classList.add('app-open');
  // On a phone one window shows at a time. The one before it stays below until this one has come.
  below(w, false); if (was && was !== w && isPhone() && !still()) { below(was, true); setTimeout(() => below(was, false), 700); }
  sync(); w.ctx.onfocus?.(); if (back) arrive(w.el, shelved(w)?.getBoundingClientRect());
}
function next() { const v = open.filter((x) => !x.min).sort((a, b) => b.el.style.zIndex - a.el.style.zIndex)[0]; active = null; if (v) focus(v); else { document.body.classList.remove('app-open'); sync(); } }
/** There to be seen, but not to be used. */
function below(w, on) { if (w.el.classList.contains('beneath') === on) return; w.el.classList.toggle('beneath', on); w.el.inert = on; }
/** Whoever was writing in it is not in it any more. */
const outOf = (w) => { const f = document.activeElement; if (w.el.contains(f)) f.blur(); };
function minimize(w) {
  if (w.min) return; endOverview(); w.min = true; outOf(w);
  leave(w.el, shelved(w)?.getBoundingClientRect(), () => { w.el.hidden = true; }); next(); nod(shelved(w), 110); // it goes first: on a phone the next one takes its place at once
}
function close(w, force) {
  if (!open.includes(w)) return true; // pressed twice
  if (!force && w.ctx.guard?.()) {
    confirm('Close without saving?', 'Your changes in this window will be lost.', 'Close anyway', () => { close(w, true); });
    return false;
  }
  w.timers.forEach(clearInterval); w.closers.forEach((f) => f());
  for (const n of ['blur', 'focusout', 'change']) w.el.addEventListener(n, (e) => e.stopImmediatePropagation(), true); // it is closed: nothing in it hears of anything any more
  open.splice(open.indexOf(w), 1); outOf(w); leave(w.el, null, () => w.el.remove()); w.el.classList.remove('active'); next(); lookAgain();
  return true;
}
addEventListener('popstate', () => {
  const d = document.querySelector('dialog[open]'); // it stands above everything else, so it goes first
  if (d && isPhone()) { d.close(); history.pushState({ win: 1 }, ''); return; }
  if (endOverview()) { history.pushState({ win: 1 }, ''); return; }
  if (!isPhone() || !active) return;
  if (active.ctx.back?.()) { history.pushState({ win: 1 }, ''); return; }
  if (!close(active)) history.pushState({ win: 1 }, '');
});
function track(e, move, done) {
  const z = zoom(), sx = e.clientX, sy = e.clientY, el = e.currentTarget;
  el.setPointerCapture(e.pointerId);
  const mv = (v) => move((v.clientX - sx) / z, (v.clientY - sy) / z, v);
  const up = (v) => { el.removeEventListener('pointermove', mv); el.removeEventListener('pointerup', up); el.removeEventListener('pointercancel', up); done?.(v); };
  el.addEventListener('pointermove', mv); el.addEventListener('pointerup', up); el.addEventListener('pointercancel', up);
}
function drag(w, e) {
  if (e.button || e.target.closest('button') || isPhone()) return;
  let s = { ...w.r }, k = null, moved = false;
  const ghost = h('div', { id: 'snap', hidden: true });
  document.body.append(ghost);
  track(e, (dx, dy, v) => {
    if (!moved && Math.hypot(dx, dy) < 4) return;
    if (!moved) stand(w.el);
    if (!moved && w.back) { const b = w.back; unsnap(w, true); s = { ...b, x: v.clientX / zoom() - b.w / 2, y: s.y }; }
    moved = true;
    place(w, { x: s.x + dx, y: Math.max(area().y, s.y + dy) });
    const L = v.clientX < 12, R = v.clientX > innerWidth - 12, T = v.clientY / zoom() < area().y + 6, hi = v.clientY < innerHeight * .25, lo = v.clientY > innerHeight * .75;
    k = L ? (hi ? 'tl' : lo ? 'bl' : 'left') : R ? (hi ? 'tr' : lo ? 'br' : 'right') : T ? 'max' : null;
    ghost.hidden = !k;
    if (k) { const r = snapRect(k); Object.assign(ghost.style, { left: `${r.x}px`, top: `${r.y}px`, width: `${r.w}px`, height: `${r.h}px`, zIndex: z }); }
  }, () => { ghost.remove(); if (k) snap(w, k); else if (moved) { fit(w); remember(w); } });
}
function resize(w, d, e) {
  if (e.button) return;
  e.stopPropagation(); focus(w); stand(w.el);
  w.back = null; w.max = false; w.el.classList.remove('max'); signs(w);
  const s = { ...w.r };
  track(e, (dx, dy) => {
    const [n, s1, e1, w1] = [...'nsew'].map((k) => d.includes(k)), W = e1 ? s.w + dx : w1 ? s.w - dx : s.w, H = s1 ? s.h + dy : n ? Math.min(s.h - dy, s.y + s.h - area().y) : s.h;
    // A window may be narrow or low, not both: nothing would be left for what the app shows.
    const tight = W < 512 && H < 420, up = n || s1, r = { w: Math.max(tight && !up ? 512 : 340, W), h: Math.max(tight && up ? 420 : 300, H) };
    place(w, { ...r, x: w1 ? s.x + s.w - r.w : s.x, y: n ? s.y + s.h - r.h : s.y });
  }, () => remember(w));
}

// ---- Icon menus ----
function iconMenu(a, e) {
  const phone = isPhone(), list = phone ? prefs.phoneDock : prefs.dock.items, i = list.indexOf(a.id);
  const put = (l) => { if (phone) prefs.phoneDock = l; else prefs.dock.items = l; save(); };
  const move = (by) => put(moved(list, a.id, by)), names = () => catalogue().map((x) => x.id), ids = names(), at = ids.indexOf(a.id);
  const shift = (by) => { prefs.order = moved(names(), a.id, by); save(); };
  const inDock = e.target?.closest?.('#dock') || e.currentTarget?.closest?.('#dock');
  menu([
    { label: 'Open', icon: 'external-link', run: () => launch(a.id) },
    a.docker && !guest() && { label: 'Manage app', icon: 'settings', run: () => openWin(REG.get('store'), { app: a.docker.id }) }, null,
    i < 0 ? { label: 'Put on the shelf', icon: 'plus', off: phone && list.length > 4, run: () => put([...list, a.id]) } : { label: 'Take off the shelf', icon: 'minus', run: () => put(list.filter((x) => x !== a.id)) },
    inDock && i > 0 && { label: 'Move back', icon: 'arrow-left', run: () => move(-1) },
    inDock && i >= 0 && i < list.length - 1 && { label: 'Move forward', icon: 'chevron-right', run: () => move(1) },
    !inDock && at > 0 && { label: 'Move earlier', icon: 'arrow-left', run: () => shift(-1) },
    !inDock && at < ids.length - 1 && { label: 'Move later', icon: 'chevron-right', run: () => shift(1) }, null,
    { label: 'Change name and icon', icon: 'pencil', run: () => editLook(a) },
    a.link && { label: 'Change address', icon: 'link', run: () => editLink(a.link) },
    a.link ? { label: 'Delete', icon: 'trash-2', danger: true, run: () => { prefs.links = prefs.links.filter((l) => l.id !== a.id); save(); toast(`${a.name} deleted`, { action: 'Undo', run: () => { prefs.links.push(a.link); save(); } }); } }
      : a.id !== 'settings' && { label: 'Hide', icon: 'eye-off', run: () => { prefs.hidden.push(a.id); save(); toast(`${a.name} is hidden. Search still finds it`, { action: 'Undo', run: () => { prefs.hidden = prefs.hidden.filter((x) => x !== a.id); save(); } }); } },
  ], e);
}
// ---- Icons on the home screen ----
const DRAG = 'application/x-praxel-app';
/** With a mouse, icons can be dragged to another place, onto the shelf, or off it. */
function draggable(b, a, drop) {
  if (!matchMedia('(pointer:fine)').matches) return b;
  b.draggable = true;
  b.addEventListener('dragstart', (e) => { e.dataTransfer.setData(DRAG, a.id); e.dataTransfer.effectAllowed = 'move'; });
  b.addEventListener('dragover', (e) => { if (e.dataTransfer.types.includes(DRAG)) { e.preventDefault(); e.stopPropagation(); b.classList.add('drop'); } });
  b.addEventListener('dragleave', () => b.classList.remove('drop'));
  b.addEventListener('drop', (e) => { b.classList.remove('drop'); const id = e.dataTransfer.getData(DRAG); if (!id) return; e.preventDefault(); e.stopPropagation(); if (id !== a.id) drop(id); });
  return b;
}
const before = (list, id, at) => { const l = list.filter((x) => x !== id), i = l.indexOf(at); l.splice(i < 0 ? l.length : i, 0, id); return l; };
function appButton(a) {
  const off = a.docker && !['running', 'partial'].includes(a.docker.state);
  const b = h('button', { type: 'button', class: 'app', 'data-id': a.id, onclick: () => launch(a.id) }, tile(a, off), h('span', { class: `name ${off ? 'stopped' : ''}` }, a.name), off && h('span', { class: 'sr' }, 'stopped'));
  onMenu(b, (e) => iconMenu(a, e));
  return draggable(filling(b, a.docker?.id), a, (id) => { prefs.order = before(catalogue().map((x) => x.id), id, a.id); prefs.dock.items = prefs.dock.items.filter((x) => x !== id || a.id === id); save(); });
}
const visible = () => catalogue().filter((a) => !prefs.hidden.includes(a.id));
/** Every app, in the shape the look gives it. */
export const launchpad = () => allApps({ visible, find, button: appButton, launch, items: systemItems, ends: endItems }, document.querySelector('#dock [data-app=launcher]'));

// ---- The shelf ----
/** Open apps that have no place of their own on the shelf. */
const guests = () => (isPhone() ? [] : [...new Set(open.map((w) => w.app.id))].filter((x) => !prefs.dock.items.includes(x)));
/** The sign on the button for all apps. Your own icon for it, or the one in your pack, comes first. */
function startSign(os) {
  if (!os || os.swell || prefs.look.launcher || prefs.icons.set) return launcher();
  const s = h('span', { class: `art sign ${os.last ? 'dots' : ''}`, 'aria-hidden': 'true' });
  s.innerHTML = os.last ? `<svg viewBox="0 0 64 64">${[14, 32, 50].map((y) => [14, 32, 50].map((x) => `<circle cx="${x}" cy="${y}" r="5.6"/>`).join('')).join('')}</svg>` : '<svg viewBox="0 0 64 64"><path fill-rule="evenodd" d="M12 4h24a19.5 19.5 0 0 1 0 39h-5.500v17H12zM35 14.500a9.300 9.300 0 1 0 .01 0z"/></svg>';
  return s;
}
function drawDock() {
  const phone = isPhone(), ids = phone ? prefs.phoneDock.slice(0, 5) : prefs.dock.items, all = catalogue(), os = osOf(prefs.os);
  const running = guests();
  const one = (a) => {
    const b = h('button', { type: 'button', 'aria-label': a.name, 'data-app': a.id, onclick: () => {
      const w = open.filter((x) => x.app.id === a.id).at(-1);
      if (w && w === active && !phone) minimize(w); else if (w) focus(w); else launch(a.id);
    } }, tile(a, a.docker && a.docker.state === 'stopped'), h('span', { class: 'label', 'aria-hidden': 'true' }, a.name));
    onMenu(b, (e) => iconMenu(a, e));
    return phone ? b : draggable(b, a, (id) => { prefs.dock.items = before(prefs.dock.items, id, a.id); save(); });
  };
  dock.dataset.pos = taskbar() ? 'bottom' : prefs.dock.pos; dock.classList.toggle('hide', prefs.dock.hide && !phone && !taskbar()); dock.classList.toggle('full', full() && !phone);
  const pick = (l) => l.map((id) => all.find((a) => a.id === id)).filter(Boolean).map(one), word = os?.start || 'All apps', at = document.activeElement?.closest?.('#dock [data-app]')?.dataset.app;
  const start = !phone && h('button', { type: 'button', class: 'start', 'aria-label': word, 'data-app': 'launcher', onclick: launchpad }, startSign(os), h('b', { class: 'st', 'aria-hidden': 'true' }, word), h('span', { class: 'label', 'aria-hidden': 'true' }, word));
  fill(dock, !os?.last && start, !phone && os?.find && h('button', { type: 'button', class: 'find2', onclick: spotlight }, icon('search'), h('span', {}, 'Search')), pick(ids), running.length > 0 && h('span', { class: 'sep' }), pick(running), os?.last && start);
  if (at) dock.querySelector(`[data-app="${at}"]`)?.focus({ preventScroll: true });
  mark(); squeeze();
}
/** More things than the shelf is wide: they get smaller instead of falling off. */
function squeeze() {
  const root = document.documentElement.style, steps = ['tight', 'tight2', 'tight3']; bar.classList.remove(...steps);
  if (isPhone() || !B) { for (const k of ['--s', '--room', '--from']) dock.style.removeProperty(k); root.removeProperty('--dock-fit'); return; }
  const line = taskbar(), side = !line && prefs.dock.pos !== 'bottom', mid = line && prefs.tasks === 'middle', z = zoom(), W = innerWidth / z, H = innerHeight / z;
  /** Sizes the shelf for the room it has. True: its icons get very small, or do not even fit then. */
  const lay = () => {
    // In a taskbar the apps lie between the name at its start and the signs at its end.
    const a = bar.offsetLeft + (B.brand.offsetWidth && B.brand.offsetLeft + B.brand.offsetWidth + 8), b = bar.offsetLeft + B.tray.offsetLeft - 8; dock.style.setProperty('--from', `${a}px`);
    const room = Math.max(160, side ? H - bar.offsetHeight - (full() ? 12 : 50) : !line ? W - 40 : b - (mid ? a : dock.offsetLeft));
    dock.style.setProperty('--room', `${room}px`); const n = Math.max(1, dock.childElementCount), long = () => (side ? dock.scrollHeight : dock.scrollWidth);
    let s = prefs.dock.size; const over = () => { dock.style.setProperty('--s', `${s}px`); return long() - room; };
    for (let i = 0, o; i < 5 && (o = over()) > 1 && s > 22; i++) s = Math.max(22, Math.min(s - 1, Math.floor(s - o / n)));
    dock.style.setProperty('--s', `${s}px`); root.setProperty('--dock-fit', `${s}px`);
    // In the middle of the screen, or as near to it as the signs at the end allow.
    if (mid) dock.style.setProperty('--from', `${Math.max(a, Math.min((W - dock.offsetWidth) / 2, b - dock.offsetWidth))}px`);
    return s < Math.min(28, prefs.dock.size) || long() - room > 1;
  };
  // What gives way in a full bar: the load figures first, then the name of the job that runs, then a clock in the middle moves to the end.
  const clock = () => getComputedStyle(B.time).position === 'absolute' && B.tray.offsetLeft < B.time.offsetLeft + B.time.offsetWidth / 2 + 4;
  for (const c of [...steps, '']) { const small = lay(); if (!c || !(line ? small : clock())) break; bar.classList.add(c); }
}
/** Icons grow under the pointer, and their neighbours a little less. */
function swell(e) {
  const on = e.type === 'pointermove' && e.pointerType === 'mouse' && prefs.motion && osOf(prefs.os)?.swell && !isPhone() && !taskbar() && !matchMedia('(prefers-reduced-motion:reduce)').matches, up = prefs.dock.pos === 'bottom';
  for (const b of dock.querySelectorAll('[data-app]')) {
    if (!on) { b.style.removeProperty('--m'); continue; }
    const r = b.getBoundingClientRect(), d = Math.abs((up ? e.clientX - (r.left + r.right) / 2 : e.clientY - (r.top + r.bottom) / 2) / zoom()) / (prefs.dock.size * 2.4); b.style.setProperty('--m', (1 + (d < 1 ? .5 * Math.cos((d * Math.PI) / 2) ** 2 : 0)).toFixed(3));
  }
}
/** Little tickets on the shelf edge show what is open. */
function mark() { for (const b of dock.querySelectorAll('[data-app]')) { const on = open.some((w) => w.app.id === b.dataset.app); b.classList.toggle('run', on); b.classList.toggle('front', on && active?.app.id === b.dataset.app); } }

// ---- The time, the state of things, and the home screen ----
const pct = (v) => `${Math.round(v || 0)}%`;
export { clock, bigTime, longDay } from './clock.js';
let now = null, homeUnits = null, homeFit = null;
/** One plain sentence about the server, instead of a greeting. */
function sentence() {
  const go = (t, run) => h('button', { type: 'button', onclick: run }, t), up = S.apps.filter((a) => a.state === 'running').length, n = S.alerts.length, who = me.name ? `, ${me.name}` : '';
  if (S.off) return 'Your server is not answering. PraxelOS keeps trying.';
  if (guest()) return S.apps.length ? `${S.apps.length === 1 ? 'One app is' : `${S.apps.length} apps are`} here for you${who}.` : `No app is here for you yet${who}. Whoever looks after this server can choose some.`;
  if (!S.metrics) return 'Asking your server how it is.';
  if (n) return [go(S.alerts[0].text.replace(/\.$/, ''), () => launch(S.alerts[0].open)), n > 1 && [', and ', go(n === 2 ? 'one more thing' : `${n - 1} more things`, () => notices(B.bell))], '.'];
  if (prefs.steps.on && !S.apps.length) return [`Nothing needs you${who}. `, go('Your first steps', () => launch('start')), ' are waiting.'];
  return `Nothing needs you${who}. ${up ? (up === 1 ? 'One app is running.' : `${up} apps are running.`) : S.apps.length ? 'No app is running.' : 'Your first app is waiting in the App Store.'}`;
}
function drawNow() { if (!now?.isConnected) return; const [t, d, s] = now.querySelectorAll('time,.day,.state'); fill(t, bigTime()); d.textContent = longDay(); const x = sentence(), k = [x].flat(4).map((e) => e?.textContent ?? e).join(''); if (s.dataset.k !== k) { s.dataset.k = k; fill(s, x); } }
function drawHome() {
  const phone = isPhone(), style = prefs.style;
  if (document.activeElement?.closest?.('.widget') && document.activeElement.matches('input,textarea')) return; // someone is typing in a widget: the next change draws it
  // On a computer the shelf and All apps hold the built-in tools, so the desktop shows your apps and sites.
  const list = visible().filter((a) => (a.id === 'start' ? prefs.steps.on : phone ? !prefs.phoneDock.includes(a.id) : a.docker || a.link || a.addon || (style === 'home' && !prefs.dock.items.includes(a.id))));
  now = (phone || style === 'home') && h('section', { class: 'now', 'aria-label': 'Now' }, h('h1', { class: 'sr' }, prefs.name), h('time', {}), h('div', { class: 'day' }), h('p', { class: 'state', role: 'status' }));
  const box = board(phone), icons = h('div', { class: 'icons' }, list.map(appButton));
  fill(home, now, icons, box);
  drawNow(); drawWidgets();
  // On a phone the time and your apps come first, and widgets that do not fit go to the next pages.
  const paged = phone || style === 'board';
  homeUnits = !paged ? null : () => [now, ...icons.children, ...box.children].filter((e) => e && !e.hidden && e.offsetParent !== null);
  if (homeFit) homeFit.run(); else homeFit = pageFit(home, { key: 'home', dense: true, units: () => homeUnits?.() ?? null });
  if (!paged) { pageFit(icons, { key: 'icons', side: style === 'taskbar' }); if (style !== 'desktop') pageFit(box, { key: 'widgets', dense: true }); }
  tone(); requestAnimationFrame(() => requestAnimationFrame(tone));
}

// ---- The bar ----
let B = null;
export function alertRow(a) {
  return h('button', { type: 'button', class: `note ${a.level === 'error' ? 'bad' : a.level === 'warning' ? 'warn' : ''}`, style: { width: '100%', 'text-align': 'left' }, onclick: () => { document.querySelector('.pop')?.hidePopover(); launch(a.open); } }, icon(a.level === 'info' ? 'info' : 'triangle-alert'), h('span', { class: 'grow' }, a.text));
}
function notices(at) {
  const shut = (v) => v.target.closest('.pop')?.hidePopover();
  menu(null, at, h('div', { class: 'stack' }, h('h2', {}, 'Notifications'), S.alerts.length ? h('div', { class: 'stack', style: { gap: '8px' } }, S.alerts.map(alertRow)) : h('p', { class: 'muted' }, 'Nothing needs your attention.'),
    S.inbox.length > 0 && h('section', { class: 'card' }, h('div', { style: { display: 'flex', 'align-items': 'center' } }, h('h3', { class: 'grow' }, 'Earlier'), btn('Clear', async (v) => { shut(v); await api('messages', { method: 'DELETE' }).catch(oops); S.inbox = []; }, { kind: 'plain' })), S.inbox.slice(0, Math.max(2, Math.floor((innerHeight / zoom() - 330 - S.alerts.length * 54) / 64))).map((m) => h('button', { type: 'button', class: 'line', style: { width: '100%', 'text-align': 'left' }, onclick: (v) => { shut(v); launch(m.open); } }, h('div', { class: 'grow' }, h('div', {}, m.title), h('p', {}, `${m.level === 'ok' ? `${m.text}, ` : ''}${ago(m.t)}`))))),
    btn('Send these to my phone or email', (v) => { shut(v); launch('settings', { tab: 'messages' }); }, { icon: 'send' })));
}
/** Today, and the months around it. */
function calendar(from) {
  const box = h('div', { class: 'cal1' }); let at = null;
  const draw = () => { const i = [...box.querySelectorAll('button')].indexOf(document.activeElement); fill(box, sheet(at, (x) => { at = x; draw(); })); if (i >= 0) box.querySelectorAll('button')[i]?.focus(); }; draw();
  menu(null, from, h('div', { class: 'stack' }, h('div', { class: 'now1' }, h('time', { class: 'big num' }, bigTime()), h('span', { class: 'muted' }, longDay())), box));
}
/** The menus of the look with a menu bar. */
function menus() {
  const w = () => (active && !active.min ? active : null), to = (k) => () => w() && snap(w(), k), tools = () => visible().filter((a) => !a.docker && !a.link && !a.addon).slice(0, 12);
  return menubar([
    { face: [startSign({ start: 'System' }), h('span', { class: 'sr' }, 'System')], name: 'System', class: 'mb-sys', items: systemItems },
    { face: B.app2, name: 'The open app', class: 'mb-app', items: () => (w() ? [{ label: `About ${w().app.name}`, icon: 'info', run: () => about(w().app) }, { label: 'Change its icon', icon: 'palette', run: () => { const a = find(w().app.id); if (a) editLook(a); } }, null, { label: `Hide ${w().app.name}`, run: () => minimize(w()) }, { label: 'Hide the others', off: open.length < 2, run: () => { const me = w(); for (const x of open) if (x !== me) { x.min = true; x.el.hidden = true; } focus(me); } }, null, { label: `Close ${w().app.name}`, run: () => close(w()) }]
      : [{ label: 'Change the look', icon: 'palette', run: () => launch('settings', { tab: 'look' }) }, { label: 'Add widgets', icon: 'plus', run: gallery }, { label: 'Add a website', icon: 'link', run: () => editLink() }]) },
    { face: 'Go', name: 'Go', items: () => [...tools().map((a) => ({ label: a.name, icon: a.icon, run: () => launch(a.id) })), null, { label: 'All apps', icon: 'layout-grid', run: launchpad }, { label: 'Search', icon: 'search', keys: 'Ctrl K', run: spotlight }] },
    { face: 'Window', name: 'Window', items: () => [{ label: 'Minimize', off: !w(), keys: 'Ctrl Alt ↓', run: () => minimize(w()) }, { label: w()?.back ? 'Back to its size' : 'Full size', off: !w(), keys: 'Ctrl Alt ↑', run: () => (w().back ? unsnap(w()) : snap(w(), 'max')) }, null, { label: 'Left half', off: !w(), keys: 'Ctrl Alt ←', run: to('left') }, { label: 'Right half', off: !w(), keys: 'Ctrl Alt →', run: to('right') }, ...['tl', 'tr', 'bl', 'br'].map((k) => ({ label: SNAPS[1][1].find(([x]) => x === k)[1], off: !w(), run: to(k) })), open.length ? null : false, ...open.slice(-8).map((x) => ({ label: x.app.name, on: x === active, run: () => focus(x) }))] },
  ]);
}
const about = (a) => dialog({ title: a.name, body: h('div', { class: 'about1' }, tile(a), h('p', {}, a.addon?.about || a.words || (a.docker ? 'An app from the store, running on your server.' : 'A part of PraxelOS.'))), actions: [] });
function buildBar() {
  const b = (label, ic, run, cls = '') => h('button', { type: 'button', class: cls, 'aria-label': label, title: label, onclick: run }, icon(ic));
  B = { app: h('span', { class: 'now-app cut hide-p' }), app2: h('span', { class: 'cut' }), off: h('span', { class: 'chip bad', style: { 'align-self': 'center', padding: '0 10px' }, hidden: true }, 'No connection'), work: h('span', { class: 'cut', style: { 'max-width': '210px' } }), cpu: h('span', { class: 'num' }, '–'), mem: h('span', { class: 'num' }, '–'), badge: h('span', { class: 'badge num' }), t: h('span', { class: 't' }), d: h('span', { class: 'd' }) };
  B.jobs = h('button', { type: 'button', hidden: true, onclick: () => launch('activity', { job: S.jobs.find((j) => j.status === 'running')?.id }) }, h('span', { class: 'ring' }), B.work);
  B.load = h('button', { type: 'button', class: 'hide-p load', title: 'Processor and memory', onclick: () => launch('monitor') }, icon('cpu'), B.cpu, icon('memory-stick'), B.mem);
  B.bell = h('button', { type: 'button', onclick: (e) => notices(e.currentTarget) }, icon('bell'), B.badge);
  B.name = h('span', { class: 'hide-p' }); B.menu = h('span', { class: 'sr' }, 'menu');
  B.brand = h('button', { type: 'button', class: 'brand', onclick: (e) => (osOf(prefs.os)?.overview && !isPhone() ? launchpad() : systemMenu(e.currentTarget)) }, thing('launcher'), B.name, B.menu);
  B.search = b('Search (Ctrl K)', 'search', spotlight, 'find1'); B.sys = b('Restart, shut down or sign out', 'power', (e) => systemMenu(e.currentTarget), 'sys1');
  B.time = h('button', { type: 'button', class: 'time num', onclick: (e) => calendar(e.currentTarget) }, B.t, B.d); B.desk = h('button', { type: 'button', class: 'desk1', 'aria-label': 'Show the desktop', title: 'Show the desktop', onclick: showDesk });
  B.load.hidden = B.bell.hidden = guest(); // both tell about the machine
  B.tray = h('div', { class: 'tray' }, B.off, B.jobs, B.load, B.search, B.bell, b('Look', 'palette', (e) => quick(e.currentTarget)), B.sys); B.mb = menus();
  fill(bar, B.brand, B.mb, B.app, h('span', { class: 'grow' }), B.tray, B.time, B.desk); const wide = new ResizeObserver(squeeze); for (const x of [B.tray, B.brand, B.time]) wide.observe(x);
}
/** All open windows side by side, to choose one or close some. Once more: back to where you were. */
export const allWindows = () => overview({ windows: () => open, focus, close, button: (w) => shelved(w)?.getBoundingClientRect() });
/** Just outside of the screen, on the side that is nearest. */
function beside(w) { const k = zoom(), W = innerWidth, x = w.r.x * k, m = x + (w.r.w * k) / 2, at = Math.abs(m - W / 2) < W * .04 ? [x, innerHeight + 20] : [m < W / 2 ? -w.r.w * k - 20 : W + 20, w.r.y * k]; return new DOMRect(...at, w.r.w * k, w.r.h * k); }
/** All windows away, and back. */
let away = null;
function showDesk() {
  endOverview();
  const v = open.filter((w) => !w.min);
  if (v.length) { away = v; for (const w of v) { w.min = true; outOf(w); leave(w.el, beside(w), () => { w.el.hidden = true; }, { whole: true }); } next(); }
  else if (away) { for (const w of away) if (open.includes(w)) { w.min = false; w.el.hidden = false; focus(w); arrive(w.el, beside(w), { whole: true }); } away = null; }
}
/** Which parts of the bar a look has. The menu of the system is always somewhere: behind the brand, in the menu bar, in the start menu or behind the power button. */
function shapeBar() {
  const phone = isPhone(), os = phone ? null : osOf(prefs.os), inside = taskbar() && ['start', 'list'].includes(prefs.menu), text = os?.overview ? 'Activities' : prefs.name;
  B.mb.hidden = !os?.menus || taskbar(); B.app.hidden = !B.mb.hidden; B.brand.hidden = !B.mb.hidden || (!!os && taskbar()); B.sys.hidden = !os || !B.mb.hidden || inside || (!os.overview && !B.brand.hidden); B.desk.hidden = !os?.desk || !taskbar();
  const own = osOf(prefs.os) ? 'sign' : 'thing'; if (B.brand.dataset.i !== own) { B.brand.dataset.i = own; B.brand.firstChild.replaceWith(own === 'sign' ? startSign({ start: 'System' }) : thing('launcher')); }
  if (B.name.textContent !== text) B.name.textContent = text; B.menu.hidden = !!os?.overview; if (os?.overview) B.brand.removeAttribute('aria-haspopup'); else B.brand.setAttribute('aria-haspopup', 'menu');
}
/** Only what changed is touched, so a button keeps the keyboard focus. */
function drawBar() {
  if (!B) return;
  shapeBar();
  const busy = S.jobs.filter((j) => j.status === 'running'), n = S.alerts.length, put = (e, t) => { if (e.textContent !== t) e.textContent = t; };
  const name = active && !active.min ? active.app.name : ''; put(B.app, name); put(B.app2, name || prefs.name); put(B.t, clock()); put(B.d, format(osOf(prefs.os)?.numeric ? {} : { weekday: 'short', day: 'numeric', month: 'short' }).format()); if (B.time.title !== longDay()) B.time.title = longDay();
  B.off.hidden = !S.off; B.jobs.hidden = !busy.length; if (busy.length) { put(B.work, busy.length > 1 ? `${busy.length} tasks` : busy[0].title); B.jobs.title = busy.map((j) => j.title).join(', '); }
  if (S.metrics) { put(B.cpu, pct(S.metrics.now?.cpu)); put(B.mem, pct(S.metrics.now?.mem)); }
  B.badge.hidden = !n; put(B.badge, String(n)); const l = n ? `Notifications: ${n}` : 'Notifications'; if (B.bell.title !== l) { B.bell.title = l; B.bell.setAttribute('aria-label', l); }
}
let last = '';
/** Drawing the whole shelf takes a slow phone a tenth of a second, so opening an app only moves the tickets. */
function sync() { const k = guests().join(); drawBar(); if (k !== last) { last = k; drawDock(); } else mark(); }
export async function signOut() { await flush(); hideKey(); await api('auth/logout', { method: 'POST', signal: AbortSignal.timeout(8000), stay: true }).catch(() => {}); dropKey(); location.reload(); }
/** Signs out, but leaves everything open under the door that comes down. */
export { lock } from './door.js';
export function power(action) {
  const re = action === 'reboot';
  confirm(re ? 'Restart the server?' : 'Shut down the server?', re ? 'Every app stops, then starts again. This page returns when the server is back, usually within two minutes.' : `Nothing on this server will be reachable. To turn it on again you need ${S.info.oracle ? 'the Oracle Cloud console' : 'your provider\'s console, or the button on the machine'}.`, re ? 'Restart' : 'Shut down', async () => { await api('power', { body: { action } }); goAway(action); });
}
/** short: what stands in the last row of a menu with groups. */
function systemItems() {
  return [
    { label: me.name || 'You', face: face(me), run: () => launch('settings', { tab: 'you' }) }, null,
    { label: 'About this server', icon: 'info', run: () => launch('settings', { tab: 'about' }) }, { label: 'Settings', short: 'Settings', icon: 'settings', run: () => launch('settings') }, !guest() && { label: 'App Store', icon: 'store', run: () => launch('store') }, null,
    ...(isPhone() ? open.map((w) => ({ label: `Go to ${w.app.name}`, icon: w.app.icon, run: () => focus(w) })) : [{ label: 'All apps', icon: 'layout-grid', run: launchpad }]), open.length > 1 && { label: 'All open windows', icon: 'copy', keys: 'Ctrl Alt W', run: allWindows }, isPhone() && !open.length ? false : null, ...endItems()];
}
/** The ways to stop. */
function endItems() {
  return [{ label: 'Lock', short: 'Lock', icon: 'lock', keys: 'Ctrl Alt L', run: lock }, { label: 'Sign out', short: 'Sign out', icon: 'log-out', run: signOut },
    ...(guest() ? [] : [null, { label: 'Restart server', short: 'Restart', icon: 'rotate-cw', run: () => power('reboot') }, { label: 'Shut down server', short: 'Shut down', icon: 'power', danger: true, run: () => power('shutdown') }])];
}
const systemMenu = (e) => menu(systemItems(), e);
function quick(at) {
  const shut = () => document.querySelector('.pop')?.hidePopover(), os = osOf(prefs.os), own = os?.accent[document.documentElement.dataset.theme === 'paper' ? 0 : 1];
  menu(null, at, h('div', { class: 'stack look2' }, h('h2', {}, 'Look'), osCards(() => { shut(); }, true),
    h('div', { class: 'wrapseg' }, seg(themes().filter(([k]) => k !== 'contrast').map(([k, n]) => [k, k === 'auto' ? 'Device' : n]), prefs.theme, (v) => { prefs.theme = v; save(); }, 'Theme')),
    h('div', {}, h('p', { class: 'muted small', style: { 'margin-bottom': '6px' } }, os ? 'Your colour' : 'Paint on frames and the shelf'), os ? swatches([[`From ${os.name}`, own], ...COLOURS.filter(([, c]) => c !== own).slice(0, 6)], prefs.accent || own, (c) => { prefs.accent = c === own ? '' : c; save(); }) : swatches(PAINTS, prefs.paint, (c) => { prefs.paint = c; save(); })),
    h('label', { class: 'field', style: { margin: 0 } }, h('span', {}, 'Darken the wallpaper'), h('input', { type: 'range', min: 0, max: 70, value: String(prefs.wallpaper.dim), oninput: (v) => { prefs.wallpaper.dim = +v.target.value; save(false); } })),
    h('div', { class: 'both1' }, prefs.wallpaper.kind === 'scene' && btn('Draw another view', () => redrawScene(), { icon: 'image' }), btn('Everything else', () => { shut(); launch('settings', { tab: 'look' }); }, { icon: 'settings' }))));
}

// ---- Search everything ----
export function spotlight() {
  if (document.getElementById('spot')) return;
  let items = [], at = 0, wait;
  // As many as fit without scrolling, also above the keyboard of a phone. Its visual viewport is what the keyboard leaves.
  const room = window.visualViewport || window, tall = () => Math.min(innerHeight, room.height || innerHeight) / zoom();
  const most = () => (tall() <= 500 ? (innerWidth < 560 ? 1 : 2) * Math.floor((tall() - 90) / 46) : Math.max(4, Math.min(9, Math.floor(tall() * .5 / 46))));
  const list = h('ul', { role: 'listbox', id: 'spot-list' });
  const go = (x) => { d.close(); x.run(); };
  const draw = () => { fill(list, items.map((x, i) => h('li', { role: 'option', id: `so${i}`, 'aria-selected': String(i === at), onclick: () => go(x), onpointermove: () => { if (at !== i) { at = i; point(); } } }, x.act ? icon(x.icon) : tile(x), h('span', { class: 'grow cut' }, x.name), h('span', { class: 'muted small cut', style: { 'max-width': '45%' } }, x.kind)))); if (!items.length) fill(list, h('li', { class: 'muted' }, 'Nothing with that name')); point(); };
  const point = () => { [...list.children].forEach((l, i) => l.setAttribute('aria-selected', String(i === at))); input.setAttribute('aria-activedescendant', items.length ? `so${at}` : ''); list.children[at]?.scrollIntoView({ block: 'nearest' }); };
  const act = (name, ic, run, words = '') => ({ name, icon: ic, act: true, kind: 'Action', run, words });
  const pool = () => [...catalogue().map((a) => ({ ...a, kind: a.link ? 'Website' : a.docker ? 'App' : a.addon ? 'Add-on' : 'Tool', run: () => launch(a.id) })),
    act('Add a website', 'link', () => editLink(), 'shortcut bookmark'), act('Change wallpaper', 'image', () => launch('settings', { tab: 'look' }), 'background theme'), act('Your name and picture', 'user', () => launch('settings', { tab: 'you' }), 'profile account password face'),
    ...(guest() ? [] : [act('New terminal', 'terminal', () => launch('terminal', { fresh: true }), 'shell'), act('Install software updates', 'download', () => launch('updates')), act('Add an icon pack', 'palette', chooseIcons, 'icons android material theme look'), act('Add a person', 'user', () => launch('settings', { tab: 'people' }), 'user account guest family invite'), act('Date and time zone', 'clock', () => launch('settings', { tab: 'machine' }), 'clock hostname server name'),
      act('Back up now', 'archive', () => launch('backups'), 'restore copy'), act('Ask AI', 'sparkles', () => launch('ai'), 'chat'), act('Restart server', 'rotate-cw', () => power('reboot'), 'reboot'), act('Shut down server', 'power', () => power('shutdown'), 'power off')]),
    ...S.fleet.map((x) => ({ ...act(`Terminal on ${x.name}`, 'server', () => launch('terminal', { host: x.id, title: x.name }), 'ssh'), kind: 'Server' })), ...S.fleet.map((x) => ({ ...act(`Files on ${x.name}`, 'folder', () => launch('files', { host: x.id }), 'sftp'), kind: 'Server' })),
    ...Object.entries(OS).map(([k, v]) => act(`Look like ${v.name}`, 'palette', () => wearOS(k), 'theme style system os linux windows')), ...Object.entries(STYLES).map(([k, v]) => act(`Use the ${v[0]} layout`, 'palette', () => setStyle(k), 'look theme style')), act('Add widgets', 'layout-grid', gallery),
    act('All open windows', 'copy', allWindows, 'overview switch task view'), act('Keyboard shortcuts', 'keyboard', () => launch('settings', { tab: 'keys' }), 'keys help'), act('Lock', 'lock', lock, 'screen away'), act('Sign out', 'log-out', signOut, 'logout')];
  const find = () => {
    const t = input.value.trim().toLowerCase(); at = 0;
    items = pool().filter((x) => !t || `${x.name} ${x.words || ''}`.toLowerCase().includes(t)).slice(0, most()); draw();
    clearTimeout(wait);
    if (t.length > 2 && !guest()) wait = setTimeout(async () => {
      try { const r = await api(`files/search?${q({ q: t })}`); if (input.value.trim().toLowerCase() !== t) return; const files = r.entries.slice(0, 5).map((f) => ({ name: f.name, kind: f.path.replace(/\/[^/]*$/, '') || '/', icon: f.dir ? 'folder' : 'file', run: () => launch('files', f.dir ? { path: f.path } : { open: f.path }) })); items = [...items.slice(0, Math.max(2, most() - files.length)), ...files].slice(0, most()); draw(); } catch { /* files are an extra here */ }
    }, 250);
  };
  const input = h('input', { type: 'text', placeholder: 'Search apps, actions and files', 'aria-label': 'Search', role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'spot-list', autocomplete: 'off', spellcheck: false, oninput: find, onkeydown: (e) => {
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); at = (at + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % (items.length || 1); point(); } else if (e.key === 'Enter' && items[at]) { e.preventDefault(); go(items[at]); }
  } });
  const d = h('dialog', { id: 'spot', 'aria-label': 'Search', closedby: 'any', onclose: () => { shut(d); room.removeEventListener('resize', find); }, onclick: (e) => { if (e.target === d) d.close(); } }, input, list);
  document.body.append(d); d.showModal(); lift(); find(); room.addEventListener('resize', find);
}

// ---- Live data ----
let seenApps, ready = false, round = 0, latest = 0;
const redraw = () => { if (ready) { drawHome(); drawDock(); } };
export async function refreshApps(l) { try { const r = (await l) || (await api('apps')), now = JSON.stringify(r); if (now === seenApps) return; seenApps = now; S.apps = r.apps; S.dockerError = r.error; document.dispatchEvent(new Event('apps')); redraw(); } catch { /* shown in the App Store */ } }
export async function refreshJobs() {
  try {
    const n = ++round, l = await api('jobs'); if (n < latest) return; latest = n; const was = S.jobs; S.jobs = l; // two may ask at once, and each end is told once
    watchWork(S.jobs, api, refreshJobs, (id) => S.apps.find((a) => a.id === id)?.state === 'running');
    for (const j of S.jobs) if (j.status !== 'running' && was.find((x) => x.id === j.id)?.status === 'running') {
      const app = /^Install (.+)/.exec(j.title)?.[1], a = app && S.apps.find((x) => x.id === j.app);
      if (j.status === 'done') toast(app ? `${app} is ready` : `${j.title}: done`, { wait: true, ...((a?.port || a?.url) && { action: 'Open', run: () => launch(`app-${j.app}`) }) }); else if (j.status === 'failed') toast(app ? `${app} was not installed` : `${j.title} did not work`, { wait: true, bad: true, action: 'See why', run: () => launch('activity', { job: j.id }) });
      refreshApps(); document.dispatchEvent(new CustomEvent('job-end', { detail: j }));
    }
    const k = S.jobs.map((j) => j.id + j.status).join(); if (k !== S.worked) { S.worked = k; drawWidgets('jobs'); }
    drawBar();
  } catch { /* next round */ }
}
async function sites() { if (guest()) return; for (const l of prefs.links) { S.sites[l.id] = await api(`check?${q({ url: l.url })}`).catch(() => ({ up: false })); drawWidgets('sites'); } }
/** Call after starting a job so its progress shows at once. */
export function jobStarted(r, show) { if (show) launch('activity', { job: r.job }); return refreshJobs().then(() => refreshApps()); }

/** given: the lists of apps and add-ons, asked for together with the settings. Usually they are here by now and everything is drawn once. Late ones do not hold up the desktop. */
export async function start(given = {}) {
  await Promise.race([Promise.all([refreshApps(given.apps), refreshAddons(given.addons)]), new Promise((r) => setTimeout(r, 150))]); ready = true;
  home = h('div', { id: 'home' }); dock = h('nav', { id: 'dock', 'aria-label': 'Shelf' }); bar = h('header', { id: 'bar' }); wins = h('main', { id: 'wins' });
  fill(root, home, wins, dock, bar); buildBar(); forDesk({ apps: catalogue, launch }); if (!guest()) catchFiles();
  home.addEventListener('contextmenu', (e) => { if (e.target.closest('.app,.widget,.addw')) return; e.preventDefault(); menu([{ label: 'Add widgets', icon: 'plus', run: gallery }, { label: 'Add a website', icon: 'link', run: () => editLink() }, null, prefs.wallpaper.kind === 'scene' && { label: 'Draw another view', icon: 'image', run: redrawScene }, { label: 'Wallpaper, paint and icons', icon: 'palette', run: () => launch('settings', { tab: 'look' }) }, !guest() && null, !guest() && { label: 'Open Terminal', icon: 'terminal', run: () => launch('terminal') }], e); });
  // An icon dragged off the shelf leaves it; one dropped on its end joins it.
  for (const n of ['pointermove', 'pointerleave']) dock.addEventListener(n, swell);
  // Typefaces arrive one after another. The pages are made again once for all of them.
  let late = 0; document.fonts?.addEventListener('loadingdone', () => { squeeze(); clearTimeout(late); late = setTimeout(() => document.dispatchEvent(new Event('pages')), 60); });
  dock.addEventListener('dragover', (e) => { if (e.dataTransfer.types.includes(DRAG)) e.preventDefault(); });
  dock.addEventListener('drop', (e) => { const id = e.dataTransfer.getData(DRAG); if (id) { e.preventDefault(); prefs.dock.items = [...prefs.dock.items.filter((x) => x !== id), id]; save(); } });
  home.addEventListener('dragover', (e) => { if (e.dataTransfer.types.includes(DRAG)) e.preventDefault(); });
  home.addEventListener('drop', (e) => { const id = e.dataTransfer.getData(DRAG); if (id && prefs.dock.items.includes(id)) { e.preventDefault(); prefs.dock.items = prefs.dock.items.filter((x) => x !== id); save(); } });
  const draw = () => { drawBar(); drawHome(); drawDock(); };
  draw();
  /** Draws again around whoever is at it: the words, the cursor and the frame of the keyboard stay where they are. */
  const around = () => {
    const on = document.activeElement, own = on?.closest('#home [data-id]'); if (!own) return draw();
    const n = [...own.querySelectorAll(on.localName)].indexOf(on), at = on.matches('textarea,input:not([type=checkbox])') && [on.selectionStart, on.selectionEnd]; on.blur(); draw();
    const there = home.querySelector(`[data-id="${CSS.escape(own.dataset.id)}"]`), to = n < 0 ? there : there?.querySelectorAll(on.localName)[n]; if (!to) return;
    if (at && on.localName === 'input') to.value = on.value; to.focus({ preventScroll: true }); if (at) to.setSelectionRange(...at);
  };
  document.addEventListener('prefs', (e) => {
    around(); const l = catalogue(); if (e.detail === 'far' && prefs.links.some((x) => !S.sites[x.id])) sites();
    // An open window wears the icon its app has now.
    open.forEach((w) => { signs(w); if (!isPhone()) fit(w); const a = l.find((x) => x.id === w.app.id); if (a) w.el.querySelector('.tb>.art')?.replaceWith(tile(a)); });
  });
  document.addEventListener('links', sites);
  let phone = isPhone();
  addEventListener('resize', () => { if (phone !== isPhone()) { phone = isPhone(); draw(); if (phone && active) history.pushState({ win: 1 }, ''); } if (!phone) { drawDock(); open.forEach((w) => { if (!w.max) inside(w); fit(w); }); } });
  addEventListener('keydown', (e) => {
    if (locked()) return;
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k' && !e.target.closest?.('.xterm')) { e.preventDefault(); spotlight(); }
    // The letters by their place on the keyboard. AltGr is Ctrl and Alt on some, and there it writes letters.
    const key = e.ctrlKey && e.altKey && !e.getModifierState('AltGraph') && { KeyL: lock, KeyD: showDesk, KeyW: allWindows, Space: allWindows }[e.code]; if (key) { e.preventDefault(); key(); }
    if (e.key === '?' && !e.ctrlKey && !e.metaKey && !e.target.closest?.('input,textarea,select,[contenteditable],.xterm,dialog')) { e.preventDefault(); launch('settings', { tab: 'keys' }); }
    if (e.ctrlKey && e.altKey && active && !isPhone()) { const k = { ArrowLeft: 'left', ArrowRight: 'right', ArrowUp: 'max' }[e.key]; if (k) { e.preventDefault(); snap(active, k); } else if (e.key === 'ArrowDown') { e.preventDefault(); if (active.back) unsnap(active); else minimize(active); } }
  });
  addEventListener('beforeunload', (e) => { if (open.some((w) => w.ctx.guard?.())) e.preventDefault(); });
  // Under the door nothing is asked. Afterwards everything is brought up to date at once.
  const loop = (ms, fn) => { const run = () => { if (!document.hidden && !locked()) fn(); }; run(); setInterval(run, ms); for (const e of ['visibilitychange', 'signed-in']) document.addEventListener(e, run); };
  // The installed app's shortcuts open one tool, such as /?open=terminal. Only built-in tools, never a link.
  const first = new URLSearchParams(location.search).get('open'); if (first) { history.replaceState(null, '', '/'); if (REG.has(first)) launch(first); }
  let missed = 0, held = false, carried = false, typed = 0;
  for (const [n, f] of Object.entries({ pointerdown() { held = true; carried = false; }, pointerup() { held = false; }, pointercancel() { held = false; }, dragstart() { carried = true; }, dragend() { carried = false; }, input() { typed = Date.now(); } })) addEventListener(n, f, true);
  /** Nobody holds, writes or chooses anything at the moment. */
  const free = () => !held && !carried && Date.now() - typed > 5000 && !document.querySelector('[popover=auto]:popover-open');
  const mine = /\/v\/([^/]+)\//.exec(import.meta.url)?.[1]; let told;
  /** Somebody brought a newer PraxelOS while this page was open. With nothing open it loads by itself, but only
      once for each: something on the way may hold on to the old page. */
  const renewed = () => {
    const { version: v, build: b } = S.metrics; if (!mine || !b || b === mine || b === told || onStage() || document.querySelector('dialog[open]')) return;
    const quiet = !open.length && free() && !unsaved() && !document.activeElement?.matches('input,textarea');
    if (quiet && sessionStorage.getItem('praxel-build') !== b) { sessionStorage.setItem('praxel-build', b); location.reload(); return; }
    told = b; toast(`PraxelOS ${v} is running now. Reload this page to use it`, { action: 'Reload', run: () => location.reload(), more: [['Later', () => {}]], stay: true });
  };
  const metrics = async () => {
    try { S.metrics = await api('metrics'); hear(S.metrics.rev, free).then(renewed); S.net.push(S.metrics.now); if (S.net.length > 45) S.net.shift(); missed = 0; drawWidgets('metrics'); } catch (e) { if (!e.status) missed++; }
    if (S.off !== missed > 1) { S.off = missed > 1; if (!S.off) refreshApps(); }
    if (S.metrics?.me !== undefined && S.metrics.me !== mine1) { if (mine1 !== undefined) changed(); mine1 = S.metrics.me; }
    drawBar(); drawNow();
  };
  /** Somebody changed what this person may do, or they changed their name on another device. */
  let mine1; const changed = async () => { const was = me.role + me.fresh; try { await whoAmI(); } catch { return; } if (was !== me.role + me.fresh) return location.reload(); document.dispatchEvent(new Event('me')); refreshApps(); };
  document.addEventListener('me', () => { drawNow(); drawBar(); });
  facts().catch(oops);
  loop(4000, metrics);
  loop(20000, () => refreshApps()); // the first list came without asking Docker
  if (!guest()) watch(loop);
  let min = new Date().getMinutes();
  setInterval(() => { const m = new Date().getMinutes(); if (m !== min) { min = m; drawBar(); drawNow(); drawWidgets('clock'); } }, 1000);
  touched(); for (const n of ['pointerdown', 'keydown']) addEventListener(n, touched, true);
  setInterval(() => { if (prefs.idle && !locked() && quiet() > prefs.idle * 60000) lock(); }, 15000);
}
/** What only those who look after the server hear about. */
function watch(loop) {
  loop(3000, refreshJobs);
  loop(60000, async () => { try { S.alerts = await api('alerts'); drawBar(); drawNow(); drawWidgets('alerts'); } catch { /* next round */ } });
  loop(60000, sites);
  loop(30000, async () => {
    try { S.fleet = await api('fleet'); drawWidgets('fleet'); const m = await api('messages'), old = S.inbox[0]?.t || 0; S.inbox = m.inbox; drawBar(); if (old) m.inbox.filter((x) => x.t > old).slice(0, 3).forEach((x) => toast(`${x.title}${x.level === 'ok' ? `: ${x.text}` : ''}`, { wait: true, bad: x.level === 'error', action: 'Open', run: () => launch(x.open) })); } catch { /* next round */ }
  });
}
