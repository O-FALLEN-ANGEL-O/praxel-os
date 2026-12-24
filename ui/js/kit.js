// The icon pack the owner added. The server has read it and says which of its icons belongs to what. The answer is
// kept here, so the desktop looks right at once the next time, and only a new app is asked about.
import { prefs } from './prefs.js';
import { mine, link } from './key.js';

const NAME = 'praxel-icons', BUILD = new URL(import.meta.url).pathname; // another version may know better matches
const blank = (key, picks = {}) => ({ key, icons: {}, signs: null, files: null, shapes: {}, dress: {}, flat: undefined, picks });
let kit = blank('');
try { kit = { ...kit, ...JSON.parse(localStorage.getItem(NAME)) }; } catch { /* the first time, or private mode */ }
const keep = () => { try { localStorage.setItem(NAME, JSON.stringify(kit)); } catch { /* it asks again next time */ } };
/** What the server is asked about an app. A website counts as a new one when its name or address changes. */
export function wantOf(a) { const id = String(a.id || '').replace(/^(app|plugin)-/, ''), url = a.link ? a.url || a.link.url || '' : ''; return { id: url ? `${id}|${a.name}|${url}` : id, name: a.name || '', sign: a.icon || '', url }; }
/** What got no answer. It is asked again when the page opens the next time, or when another pack is put on. */
const lost = new Set();

/** What is known about the pack in use. */
function now() {
  const { set, style } = prefs.icons, key = set ? `${BUILD}|${set}|${style}` : '';
  if (kit.key !== key) { kit = blank(key, kit.picks); lost.clear(); }
  return kit;
}
/** Forget what was matched, after icons came or went. */
export function again() { kit = blank('', {}); lost.clear(); keep(); }

// ---- Asking the server, for all that is on the screen at once ----
const wait = new Map(), picks = new Map(); let timer = 0;
const ask = (map, id, what, redo) => { const w = map.get(id) || { what, redo: [] }; w.redo.push(redo); map.set(id, w); timer ||= setTimeout(flush, 15); };
async function match(set, body) {
  const r = await fetch(`/api/icons/${set}`, { method: 'POST', headers: { ...mine(), 'content-type': 'application/json' }, body: JSON.stringify(body) });
  if (!r.ok) throw new Error(String(r.status)); return r.json();
}
async function flush() {
  timer = 0;
  const apps = [...wait.values()], single = [...picks]; wait.clear(); picks.clear();
  if (apps.length && prefs.icons.set) {
    const k = now(), first = !Object.keys(k.icons).length;
    try {
      const r = await match(prefs.icons.set, { style: prefs.icons.style, want: apps.map((w) => w.what) });
      for (const [id, hit] of Object.entries(r.icons)) k.icons[id] = hit || 0;
      Object.assign(k.shapes, r.shapes); k.signs = r.signs; k.files = r.files; k.dress = r.dress || {};
      if (k.flat === undefined) { const some = Object.values(k.icons).filter((h) => h && !(h[0] in k.shapes)).slice(0, 5); if (some.length) k.flat = oneInk(await Promise.all(some.map(([n]) => inkOf(`${prefs.icons.set}/${n}`)))); }
      if (k === kit) keep();
    } catch { if (k === kit) for (const w of apps) lost.add(w.what.id); } // the drawings of PraxelOS stay
    if (first) refresh();
  }
  const sets = Map.groupBy ? Map.groupBy(single, ([at]) => at.split('/')[0]) : single.reduce((m, x) => { const s = x[0].split('/')[0]; return m.set(s, [...(m.get(s) || []), x]); }, new Map());
  for (const [set, l] of sets) {
    try {
      const r = await match(set, { pick: l.map(([at]) => +at.split('/')[1]) });
      for (const [at] of l) { const m = r.shapes[at.split('/')[1]]; kit.picks[at] = m ?? (set === prefs.icons.set && now().flat ? 1 : await inkOf(at).then((c) => (c && !bright(c) ? 1 : 0))); }
      keep();
    } catch { for (const [at] of l) lost.add(at); }
  }
  for (const w of [...apps, ...single.map((x) => x[1])]) w.redo.forEach((f) => f());
}
/** The colour of a picture that is only the outline of a sign, otherwise null. */
async function inkOf(at) {
  const i = new Image(); i.src = link(`icons/${at}`);
  try {
    await i.decode(); const c = document.createElement('canvas'); c.width = c.height = 32; const x = c.getContext('2d', { willReadFrequently: true }); x.drawImage(i, 0, 0, 32, 32);
    const d = x.getImageData(0, 0, 32, 32).data, p = []; for (let n = 0; n < d.length; n += 4) if (d[n + 3] > 200) p.push([d[n], d[n + 1], d[n + 2]]);
    if (p.length < 20 || p.length > 780) return null; // nothing there, or a full plate
    const m = [0, 1, 2].map((k) => p.reduce((s, v) => s + v[k], 0) / p.length); return p.every((v) => v.every((c1, k) => Math.abs(c1 - m[k]) < 26)) ? m : null;
  } catch { return null; }
}
const bright = (m) => Math.max(...m) - Math.min(...m) > 39;
/** Signs share one colour, so they can be printed in any ink. When each has its own, the colours belong to them. */
const oneInk = (l) => l.every(Boolean) && !(l.some(bright) && l.some((m) => m.some((v, k) => Math.abs(v - l[0][k]) > 60)));

// ---- What the drawings need ----
/** The pack's icon for an app: { at, shapes }, null when it has none, undefined until the server answers. `redo` draws again. */
export function iconOf(a, redo) {
  if (a.own && /^[0-9a-f]+\/\d+$/.test(a.own)) { const s = kit.picks[a.own], gone = lost.has(a.own); if (s === undefined && !gone) ask(picks, a.own, a.own, redo); return gone ? null : { at: a.own, shapes: s }; }
  if (!prefs.icons.set || !a.id || a.pack || a.thing || a.sign || a.pic) return null;
  const k = now(), what = wantOf(a), hit = k.icons[what.id];
  if (hit === undefined) { if (lost.has(what.id)) return null; ask(wait, what.id, what, redo); return undefined; }
  return hit ? { at: `${prefs.icons.set}/${hit[0]}`, shapes: k.shapes[hit[0]] ?? (k.flat ? 1 : 0) } : null;
}
/** Does the pack in use have signs in one colour, or pictures? */
export const inky = () => { if (!prefs.icons.set) return false; const k = now(), l = Object.values(k.icons).filter(Boolean); return l.filter(([n]) => k.shapes[n] ?? k.flat).length * 2 > l.length; };
/** What an Android pack puts behind an app it does not know. */
export const dress = () => (prefs.icons.set && now().dress.back?.length ? now().dress : null);
export const signOf = (name) => { if (!prefs.icons.set || !prefs.icons.signs) return null; const k = now(), n = k.signs?.[name]; return n === undefined ? null : k.shapes[n]; };
export const fileOf = (name) => { if (!prefs.icons.set || !prefs.icons.files) return null; const n = now().files?.[name]; return n === undefined ? null : `${prefs.icons.set}/${n}`; };
export const has = () => { const k = now(); return { signs: !!k.signs, files: !!k.files, known: Object.keys(k.icons).length > 0 }; };
/** How many of these apps wear an icon of the pack. */
export const count = (apps) => { const k = now(); return apps.filter((a) => !a.own && !a.pack && !a.thing && !a.sign && !a.pic && k.icons[wantOf(a).id]).length; };
/** Waits until all of these are known. */
export const settle = (apps) => Promise.all(apps.map((a) => new Promise((ok) => { if (iconOf(a, () => ok()) !== undefined) ok(); })));

const PATH = /^[\d\s.,eMmLlHhVvCcSsQqTtAaZz+-]+$/, num = (v, d) => (Number.isFinite(v) ? v : d), END = ['', 'round', 'square'], JOIN = ['', 'round', 'bevel'];
/** Shapes in a box of 24 by 24 as SVG. Only numbers and the letters of a path get in. */
export const shapes = (l) => (Array.isArray(l) ? l : []).filter((p) => PATH.test(p.d)).map((p) => `<path d="${p.d}"${Array.isArray(p.m) ? ` transform="matrix(${p.m.map((v) => num(v, 0)).join(' ')})"` : ''}${p.o ? ` opacity="${num(p.o, 1)}"` : ''} ${p.s ? `fill="none" stroke="currentColor" stroke-width="${num(p.s, 2)}" stroke-linecap="${END[p.c] || 'butt'}" stroke-linejoin="${JOIN[p.j] || 'miter'}"` : `fill="currentColor" stroke="none"${p.e ? ' fill-rule="evenodd"' : ''}`}/>`).join('');
let drawSign = () => '', drawThing = () => {}, seen = '';
export const drawWith = (sign, thing) => { drawSign = sign; drawThing = thing; };
/** Every small sign and every file on the screen, again. */
function refresh() {
  for (const s of document.querySelectorAll('svg.i[data-i]')) s.innerHTML = drawSign(s.dataset.i);
  for (const e of document.querySelectorAll('.art[data-t]')) drawThing(e, e.dataset.t);
}
document.addEventListener('prefs', () => { const k = JSON.stringify(prefs.icons); if (k !== seen) { seen = k; refresh(); } });
