// Everything you can customise. Stored on the server, so every device looks the same.
import { api, oops } from './core.js';
import { mix, onto, contrast } from './art.js';
import { hang } from './wall.js';
import { OS, osOf } from './themes.js';
import { scale, small } from './zoom.js';
import { join, become, same } from './join.js';

/** The paint on window frames, the shelf and the corner plate. */
export const PAINTS = [['Pine', '#2C5648'], ['Sea', '#23607E'], ['Brick', '#A63E28'], ['Umber', '#5A3A2E'], ['Slate', '#46545B'], ['Ink', '#1D2529'], ['Marigold', '#E3A136'], ['Sage', '#B5BF93'], ['Chalk', '#EFE8D8']];
/** The colour of whatever wants a click. */
export const ACCENTS = [['Amber', '#E0A458'], ['Marigold', '#E3A136'], ['Clay', '#D9855B'], ['Brick', '#C24A32'], ['Sage', '#A9B783'], ['Sky', '#8DB9C6'], ['Sea', '#2F7596']];
export const THEMES = [['auto', 'Follow this device'], ['paper', 'Paper'], ['slate', 'Slate'], ['amoled', 'Black'], ['contrast', 'High contrast']];
/** What the same five are called outside the paper-and-ink look. */
export const themes = () => (prefs.os ? THEMES.map(([k, n]) => [k, { paper: 'Light', slate: 'Dark' }[k] || n]) : THEMES);
/** The same for the looks of other systems. */
export const COLOURS = [['Blue', '#0067C0'], ['Purple', '#8250C4'], ['Pink', '#C2397F'], ['Red', '#C4314B'], ['Orange', '#C75B12'], ['Yellow', '#E0A100'], ['Green', '#2E7D32'], ['Graphite', '#5F6B7A']];
/** Four ways to lay out the same desktop. Each only sets preferences you can change afterwards. */
export const STYLES = {
  home: ['Home', 'The time, your apps on boards and a few instruments. The picture keeps the rest', { dock: { pos: 'bottom', size: 52, hide: false }, iconSize: 64, frame: 'tab' }],
  desktop: ['Desktop', 'Icons down the left, widgets anywhere you put them', { dock: { pos: 'bottom', size: 52, hide: false }, iconSize: 60, frame: 'tab' }],
  taskbar: ['Taskbar', 'One board along the bottom, plain window bars', { dock: { pos: 'bottom', size: 38, hide: false }, iconSize: 54, frame: 'bar' }],
  board: ['Dashboard', 'A wall full of instruments', { dock: { pos: 'left', size: 44, hide: false }, iconSize: 52, frame: 'tab' }],
};
export function setStyle(id) { const { dock, frame, ...v } = STYLES[id][2]; Object.assign(prefs, v, { style: id }, !prefs.os && { frame }); Object.assign(prefs.dock, dock); save(); }

/** Everything a look decides. The rest (apps, widgets, icon packs, pictures) belongs to the owner and stays. */
const PARTS = ['style', 'menu', 'tasks', 'ctl', 'frame', 'buttons', 'pack', 'plate', 'iconSize', 'paint', 'accent', 'theme'];
function worn(p = prefs) {
  const { pos, size, hide } = p.dock, { list, every, ...wallpaper } = p.wallpaper;
  return structuredClone({ ...Object.fromEntries(PARTS.map((k) => [k, p[k]])), dock: { pos, size, hide }, wallpaper });
}
function put(v, p = prefs) { const { dock, wallpaper, ...rest } = structuredClone(v); Object.assign(p, rest); Object.assign(p.dock, dock); if (!p.keepWall) Object.assign(p.wallpaper, wallpaper); }
/** Puts on the look of another system. A look keeps what you changed in it, until you choose it again while you wear it.
    Returns the way back. */
export function setOS(id) {
  const was = { os: prefs.os, looks: structuredClone(prefs.looks), worn: worn(), wall: structuredClone(prefs.wallpaper) }, from = prefs.os || 'praxel', to = OS[id];
  if (from === id) delete prefs.looks[id]; else prefs.looks[from] = was.worn;
  const own = { accent: id === 'praxel' ? DEFAULTS.accent : '', theme: to.classic || OS[from]?.classic ? 'auto' : prefs.theme };
  prefs.os = id === 'praxel' ? '' : id; put({ ...was.worn, ...own, ...to.set, ...prefs.looks[id] }); delete prefs.looks[id]; save();
  return () => { prefs.os = was.os; prefs.looks = was.looks; put(was.worn); prefs.wallpaper = was.wall; save(); };
}
const DEFAULTS = {
  v: 3, name: 'PraxelOS', owner: '', os: '', looks: {}, keepWall: false, menu: 'boards', tasks: 'middle', ctl: 'print', style: 'home', theme: 'auto', paint: '#2C5648', accent: '#E0A458', motion: true, frame: 'tab', buttons: 'right', pack: 'objects', plate: 'square', icons: { set: '', style: '', signs: true, files: true }, iconSize: 64, textSize: 100, clock24: false,
  wallpaper: { kind: 'scene', id: 'harbour', seed: 4, hour: 'auto', dim: 0, list: [], every: 'day', ink: '#2C5648' },
  dock: { pos: 'bottom', size: 52, hide: false, items: ['store', 'files', 'terminal', 'monitor', 'containers', 'backups', 'settings'] },
  phoneDock: ['files', 'terminal', 'monitor', 'store'],
  widgets: null, notes: '', todo: [], city: null, zones: ['Asia/Kolkata', 'Europe/London', 'America/New_York'], feeds: [], fahrenheit: false, snippets: [], hidden: [], order: [], look: {}, idle: 0, css: '',
  links: [], steps: { on: false, key: 0, far: 0 },
};
export let prefs = structuredClone(DEFAULTS);
const plain = (v) => v && typeof v === 'object' && !Array.isArray(v);
const merge = (d, v) => (plain(v) && plain(d) ? { ...d, ...Object.fromEntries(Object.entries(v).map(([k, x]) => [k, merge(d[k], x)])) } : v ?? d);
/** Settings saved by PraxelOS 0.2 keep their meaning in the new look. */
export function upgrade(v) {
  if (!plain(v) || v.v >= 3 || !Object.keys(v).length) return v;
  const o = { ...v, v: 3 }, w = v.wallpaper || {};
  o.wallpaper = w.kind === 'image' ? { kind: 'pictures', list: ['first'], dim: w.dim || 0 } : undefined;
  if (!v.theme || v.theme === 'midnight') o.theme = 'auto';
  if (Array.isArray(v.widgets)) o.widgets = v.widgets.map((k) => (typeof k === 'string' ? { kind: k, ...(v.wide?.includes(k) && { size: 'm' }) } : k));
  if (v.dock) { o.dock = { ...v.dock }; delete o.dock.magnify; }
  if (v.icons === 'circle') o.plate = 'round';
  for (const k of ['blur', 'icons', 'wide']) delete o[k];
  return o;
}
/** Parts of PraxelOS that put their own settings in order add themselves here. */
export const tidy = [];
/** Settings as every part expects them: complete, and in today's words. */
function full(v) {
  if (!plain(v)) throw new Error('These are no settings');
  const { rev: _, ...own } = v, p = merge(structuredClone(DEFAULTS), upgrade(own)); if (p.theme === 'midnight') p.theme = 'slate';
  for (const f of tidy) f(p); return p;
}
export function setPrefs(v) { prefs = full(v); apply(); }
export function resetPrefs() { const { links, notes, todo, snippets, feeds, city, steps } = prefs; prefs = full({ v: 3, links, notes, todo, snippets, feeds, city, steps }); save(); }

// ---- Storing them, and hearing of your other devices ----
/** `known` is what the server holds as far as this page knows, and `rev` the number it gave that. It refuses what is based
    on an older number, so two devices never undo each other: this one takes in what is new first (join.js), then sends both. */
let known = null, rev = 0, timer = 0, busy = false, sent = null, left = false, told = false, news = false;
/** A page that closes may take its last message with it. So a change the server has not confirmed also waits in this browser. */
const LEFT = 'praxel-left'; let owner = '', kept = false;
const leave = (v) => { try { if (v) localStorage.setItem(LEFT, JSON.stringify(v)); else localStorage.removeItem(LEFT); } catch { /* private mode, or no room: then there is only the message */ } kept = !!v; };
function lost() { let l = null; try { l = JSON.parse(localStorage.getItem(LEFT)); } catch { /* the same */ } leave(null); return l; }
/** The settings of the server, when the desktop opens. `who` they belong to. */
export function load(v, who) {
  rev = v.rev; prefs = full(v); known = structuredClone(prefs); owner = who;
  // Nothing was stored since, or only what was on its way when the page closed: then the server never heard of these.
  const l = lost(); try { if (l?.who === who && (l.rev === rev || (l.sent && same(full(l.sent), prefs)))) { prefs = full(l.prefs); store(0); } } catch { /* the ones of the server do */ }
  apply();
}
async function take() {
  const v = await api('prefs'), theirs = full(v), t = structuredClone(theirs);
  // A look is one thing. When both devices put one on, it is the one of this device and not half of each.
  if (prefs.os !== known.os && theirs.os !== known.os) { put(worn(known), t); t.os = known.os; }
  const all = join(known, prefs, t); known = theirs; rev = v.rev;
  if (!same(all, prefs)) { become(prefs, structuredClone(all)); news = true; }
}
export async function flush() {
  clearTimeout(timer); timer = 0; if (!known) return; if (busy) { left = true; return; }
  busy = true; left = false;
  try {
    for (let n = 0; n < 5 && !same(prefs, known); n++) {
      const now = sent = structuredClone(prefs);
      try { rev = (await api('prefs', { method: 'PUT', body: { ...now, rev }, stay: true })).rev; known = now; } catch (e) { if (e.status !== 409) throw e; await take(); }
    }
    told = false; left ||= !same(prefs, known); if (kept && !left) leave(null);
  } catch (e) { left = true; if (!told) oops(e); told = true; } // hear() tries again when the server answers
  busy = false; sent = null;
}
/** Something is still on its way to the server. */
export const unsaved = () => !!timer || busy || left;
/** Store them in a moment, once for all that changes until then. */
export function store(ms = 400) { clearTimeout(timer); timer = setTimeout(flush, ms); }
/** Apply now, store shortly after, so sliders feel instant. */
export function save(redraw = true) { apply(); if (redraw) document.dispatchEvent(new Event('prefs')); store(); }
/** Every few seconds the server says which settings it holds. Others than the known ones were made on another device.
    They show once `free` says that nobody is in the middle of something here. */
export async function hear(now, free) {
  if (!known || busy || timer) return;
  if (now !== rev) { busy = true; try { await take(); } catch { /* with the next message */ } busy = false; }
  if (left) await flush();
  if (news && free()) { news = false; apply(); document.dispatchEvent(new CustomEvent('prefs', { detail: 'far' })); document.dispatchEvent(new Event('pages')); }
}
// What was written last is stored also when the page closes right after.
const leaving = () => { if (!known || !unsaved()) return; leave({ who: owner, rev, prefs, sent }); flush(); };
document.addEventListener('visibilitychange', () => { if (document.hidden) leaving(); }); addEventListener('pagehide', leaving);
const hexOr = (c, d) => (/^#[0-9a-f]{6}$/i.test(c || '') ? c : d);
export function apply() {
  const r = document.documentElement, p = prefs, light = matchMedia('(prefers-color-scheme:light)').matches;
  const os = osOf(p.os), theme = p.theme === 'auto' ? (light || os?.classic ? 'paper' : 'slate') : p.theme, day = theme === 'paper', at = day ? 0 : 1;
  Object.assign(r.dataset, { theme, motion: p.motion ? 'on' : 'off', frame: p.frame, buttons: p.buttons, clock: p.clock24 ? '24' : '12', style: p.style in STYLES ? p.style : 'home', dock: p.style === 'taskbar' ? 'bar' : p.dock.hide ? 'none' : p.dock.pos, menu: p.menu, tasks: p.tasks, ctl: p.ctl });
  if (os) r.dataset.os = p.os; else delete r.dataset.os;
  // The looks of other systems have one colour of their own. It paints whatever is chosen, so it is their paint too.
  const accent = hexOr(p.accent, os ? os.accent[at] : '#E0A458'), paint = os ? accent : hexOr(p.paint, '#2C5648'), on = (c) => (os ? onto(c, '#FFFFFF', '#0E0E10') : onto(c)), vars = {
    '--paint': paint, '--paint-2': mix(paint, '#0A0E10', .3), '--paint-3': mix(paint, '#FBF6EA', .2), '--on-paint': on(paint), '--accent': accent, '--on-accent': on(accent),
  };
  // The accent used for words must stay readable on the sheets of this theme.
  let t = accent; const sheet = os ? (os.tint ? mix(os.sheet[at], accent, .1) : os.sheet[at]) : day ? '#E2DDCC' : '#303B40'; for (let i = 0; i < 14 && contrast(t, sheet) < 4.6; i++) t = mix(t, day ? '#1D2529' : '#FFFFFF', .14);
  vars['--accent-text'] = t;
  if (theme === 'contrast') for (const k of ['--paint', '--paint-2', '--paint-3', '--on-paint', '--accent-text']) { delete vars[k]; r.style.removeProperty(k); }
  for (const [k, v] of Object.entries(vars)) r.style.setProperty(k, v);
  r.style.setProperty('--dock-size', `${p.dock.size}px`); r.style.setProperty('--grid-icon', `${p.iconSize}px`);
  const large = enlarge();
  document.title = p.name;
  document.querySelector('meta[name=theme-color]')?.setAttribute('content', { paper: os?.bar[0] || '#F0ECDF', slate: os?.bar[1] || '#232C30' }[theme] || '#000000');
  hang(p.wallpaper);
  let c = document.getElementById('user-css');
  if (!c) { c = document.createElement('style'); c.id = 'user-css'; document.head.append(c); }
  c.textContent = new URLSearchParams(location.search).has('safe') ? '' : p.css || '';
  try { localStorage.setItem('praxel-look', JSON.stringify({ theme: p.theme, vars, os: os ? p.os : '', classic: !!os?.classic, large, text: p.textSize })); } catch { /* private mode */ }
}
/** Text and controls in the size you chose, as far as this screen has room for it. */
function enlarge() {
  const e = document.documentElement, k = scale(prefs.textSize / 100); if (e.style.getPropertyValue('--z') !== String(k)) { e.style.setProperty('--z', String(k)); e.style.setProperty('zoom', k === 1 ? '' : String(k)); }
  e.dataset.small = small(); return k;
}
addEventListener('resize', enlarge); // before anything else measures the new size
matchMedia('(prefers-color-scheme:light)').addEventListener('change', apply);
