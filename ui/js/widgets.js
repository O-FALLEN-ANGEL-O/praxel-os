// Widgets: the board they sit on, and the dialogs that change their face, panel, size, ink and icon.
// What each one shows is in faces.js.
import { h, fill, icon, tile, thing, btn, dialog, field, seg, menu, onMenu, toast, isPhone, moved } from './core.js';
import { prefs, save, tidy } from './prefs.js';
import { zoom } from './zoom.js';
import { INKS, onto, pair, mix, contrast } from './art.js';
import { swatches, iconPicker, lookOf } from './look.js';
import { KINDS, options } from './faces.js';
import { guest } from './me.js';

export { spark, meter, placeName } from './faces.js';
/** Columns and rows of the board. */
export const SIZES = { mini: ['Tiny', 1, 1], chip: ['Label', 2, 1], strip: ['Strip', 4, 1], s: ['Square', 2, 2], m: ['Wide', 4, 2], t: ['Tall', 2, 4], l: ['Large', 4, 4], xl: ['Poster', 8, 4] };
export const PANELS = [['paper', 'Paper'], ['enamel', 'Enamel'], ['slate', 'Slate'], ['bare', 'None']];
/** One click dresses every widget in the same style. */
const SETS = {
  workshop: ['Workshop', { panel: 'enamel', ink: null, health: 'needles', clock: 'dial', storage: 'tanks', calendar: 'month', network: 'chart' }],
  desk: ['Paper desk', { panel: 'paper', ink: null, health: 'bars', clock: 'numerals', storage: 'bars', calendar: 'tear', network: 'numbers' }],
  station: ['Station', { panel: 'slate', ink: null, health: 'lamps', clock: 'flip', storage: 'bars', calendar: 'week', network: 'chart' }],
  till: ['Till roll', { panel: 'paper', ink: null, health: 'tape', clock: 'numerals', storage: 'bars', calendar: 'week', network: 'numbers' }],
  quiet: ['Quiet', { panel: 'bare', ink: null, health: 'numbers', clock: 'words', storage: 'bars', calendar: 'tear', network: 'numbers' }],
};
const FIRST = [
  { kind: 'health', face: 'needles', size: 'm', panel: 'enamel' }, { kind: 'weather', face: 'now', size: 'm', panel: 'paper' }, { kind: 'calendar', face: 'tear', size: 's', panel: 'paper' },
  { kind: 'note', size: 's', panel: 'paper', ink: '#F0C463' }, { kind: 'attention', size: 'm', panel: 'paper' }, { kind: 'storage', face: 'tanks', size: 's', panel: 'slate' },
];
/** Those a guest may have. All others show something of the server. */
const FREE = ['clock', 'calendar', 'weather', 'note', 'todo', 'sign', 'photo', 'countdown', 'zones', 'news', 'launcher', 'search'];
const may = (kind) => !guest() || FREE.includes(kind);
const OLD = { gauges: { kind: 'health', face: 'needles' }, system: { kind: 'health', face: 'bars' }, notes: { kind: 'note', ink: '#F0C463' } };
/** The sizes this widget can have with the face it wears. */
const sizesOf = (w) => KINDS[w.kind].faces[w.face]?.[2] || KINDS[w.kind].sizes;
let n = 0;
const fresh = () => `w${Date.now().toString(36)}${(n++).toString(36)}`;
/** Repairs what an older version or a hand-edited file left out. Every device makes the same of it, so a widget has the same name on all of them. */
function repair(p) {
  if (!Array.isArray(p.widgets)) p.widgets = FIRST.map((w) => ({ ...w, ...(w.kind === 'note' && p.notes && { text: p.notes }) })); // notes from an older version stay
  const l = p.widgets.map((w) => (typeof w === 'string' ? { kind: w } : w)).map((w) => (OLD[w?.kind] ? { ...w, ...OLD[w.kind], ...(w.kind === 'notes' && p.notes && { text: p.notes }) } : w)).filter((w) => w && Object.hasOwn(KINDS, w.kind)), ids = new Set(l.map((w) => w.id));
  l.forEach((w, i) => { const k = KINDS[w.kind]; if (!w.id) { w.id = `${w.kind}-${i}`; while (ids.has(w.id)) w.id += 'a'; ids.add(w.id); } if (!Object.hasOwn(k.faces, w.face || '')) w.face = Object.keys(k.faces)[0]; if (!sizesOf(w).includes(w.size)) w.size = sizesOf(w)[0]; if (!PANELS.some(([x]) => x === w.panel)) w.panel = k.panel || 'paper'; });
  p.widgets.splice(0, p.widgets.length, ...l);
}
tidy.push(repair);
/** The owner's widgets. */
export function widgets() { repair(prefs); return prefs.widgets.filter((w) => may(w.kind)); }

// ---- One widget ----
const face = (w) => KINDS[w.kind].faces[w.face] || Object.values(KINDS[w.kind].faces)[0];
function dress(e, w) {
  const [, c, r] = SIZES[w.size]; e.className = `widget w-${w.kind} f-${w.face} p-${w.panel} z-${w.size}`; e.removeAttribute('style'); e.style.setProperty('--w', c); e.style.setProperty('--h', r);
  const own = pair(w.ink), ink = own?.[0] || (w.panel === 'enamel' && !prefs.os ? prefs.paint : null); if (!ink || w.panel === 'bare' || prefs.theme === 'contrast') { if (own) { e.style.setProperty('--accent', own[0]); e.style.setProperty('--on-accent', onto(own[0])); } return; }
  if (w.panel === 'slate') { e.style.setProperty('--accent', ink); e.style.setProperty('--on-accent', onto(ink)); return; }
  // Coloured paper and enamel: words in chalk or ink, whichever reads better, and quieter words only as quiet as stays readable.
  const on = onto(ink); let t = .3, soft = mix(on, ink, t); while (contrast(soft, ink) < 4.6 && t > .02) soft = mix(on, ink, t -= .05);
  const v = { '--sheet': ink, '--text': on, '--muted': soft, '--line': mix(on, ink, .4), '--border': mix(on, ink, .7), '--fill': mix(ink, on, .07), '--fill-2': mix(ink, on, .16), '--accent': on, '--on-accent': ink, '--accent-text': on, '--success': on, '--warning': on, '--danger': on, '--focus': on, '--well': mix(ink, on, .07) };
  for (const [k, x] of Object.entries(v)) e.style.setProperty(k, x);
}
function paint(e, w, sample) {
  if (e.contains(document.activeElement) && document.activeElement.matches('input,textarea')) return; // someone is typing here
  const at = e.contains(document.activeElement) ? [...e.querySelectorAll('button,a')].indexOf(document.activeElement) : -1;
  const c = face(w)[1](w, e, sample); if (c === undefined) return;
  const box = h('div', { class: 'in' }); fill(box, c); fill(e, box); if (at >= 0) e.querySelectorAll('button,a')[at]?.focus();
}
const shown = new Map();
/** How large each widget is, while they are drawn. Asked for before the first one changes: a look at the size of one after drawing another makes the browser lay out the whole page again. */
export const sizes = new Map();
/** Redraw the widgets that show what just changed. */
export function drawWidgets(what) {
  const l = [...shown.values()].filter(([w, e]) => e.isConnected && (!what || KINDS[w.kind].on.split(' ').includes(what)));
  for (const [, e] of l) sizes.set(e, [e.clientWidth, e.clientHeight]);
  try { for (const [w, e] of l) paint(e, w); } finally { sizes.clear(); }
}
function card(w) {
  const k = KINDS[w.kind], e = h('section', { 'aria-label': w.title || k.name }); dress(e, w); e.dataset.id = w.id;
  onMenu(e, (v) => widgetMenu(w, v)); carry(e, w);
  return e;
}

// ---- The board ----
let box = null;
const free = () => prefs.style === 'desktop' && !isPhone();
export function board(phone) {
  shown.clear(); const list = widgets().map((w) => { const e = card(w); shown.set(w.id, [w, e]); return e; });
  box = h('div', { class: `widgets ${free() ? 'free' : ''}` }, list, (phone || !list.length) && h('button', { type: 'button', class: 'addw', onclick: gallery }, icon('plus'), 'Add widgets'));
  if (free()) requestAnimationFrame(settle);
  return box;
}
const cell = () => { const c = getComputedStyle(box), p = document.createElement('i'); p.style.cssText = 'position:absolute;width:var(--u);height:var(--g)'; box.append(p); const r = [p.offsetWidth, p.offsetHeight]; p.remove(); return { u: r[0], g: r[1], w: box.clientWidth, h: box.clientHeight, c }; };
/** On the Desktop layout every widget has its own place, in cells. New ones look for room from the right. */
function settle() {
  if (!box?.isConnected || !free()) return;
  const { u, g, w: W, h: H } = cell(), cols = Math.max(1, Math.floor((W + g) / (u + g))), rows = Math.max(1, Math.floor((H + g) / (u + g))), taken = [];
  const hits = (x, y, c, r) => taken.some(([a, b, d, f]) => x < a + d && a < x + c && y < b + f && b < y + r), place = (e, x, y) => { e.style.left = `${W - (cols - x) * (u + g) + g}px`; e.style.top = `${y * (u + g)}px`; };
  const all = [...shown.values()].sort((a, b) => (a[0].x == null) - (b[0].x == null));
  for (const [w, e] of all) {
    const [, c, r] = SIZES[w.size]; let x, y;
    if (w.x != null) { x = Math.max(0, cols - w.x - c); y = Math.max(0, Math.min(w.y, rows - r)); } else { find: for (x = cols - c; x >= 0; x--) for (y = 0; y + r <= rows; y++) if (!hits(x, y, c, r)) break find; if (x < 0) { x = 0; y = 0; e.hidden = true; } }
    if (!e.hidden) { taken.push([x, y, c, r]); place(e, x, y); }
  }
}
addEventListener('resize', () => { if (free()) settle(); });
/** With a mouse a widget is dragged by any part of it. A small move is still a click. */
function carry(e, w) {
  e.addEventListener('pointerdown', (d) => {
    if (d.button || d.pointerType !== 'mouse' || d.target.closest('input,textarea,select')) return;
    const z = zoom(), from = [d.clientX, d.clientY], l = parseFloat(e.style.left) || 0, t = parseFloat(e.style.top) || 0; let on = false, over = null;
    const move = (m) => {
      const dx = (m.clientX - from[0]) / z, dy = (m.clientY - from[1]) / z; if (!on && Math.hypot(dx, dy) < 7) return;
      if (!on) { on = true; e.classList.add('held'); e.setPointerCapture(d.pointerId); getSelection().removeAllRanges(); }
      if (free()) { e.style.left = `${l + dx}px`; e.style.top = `${t + dy}px`; return; }
      e.style.translate = `${dx}px ${dy}px`; const x = document.elementsFromPoint(m.clientX, m.clientY).map((y) => y.closest('.widget')).find((y) => y && y !== e && box.contains(y));
      if (x !== over) { over?.classList.remove('drop'); over = x; over?.classList.add('drop'); }
    };
    const up = () => {
      removeEventListener('pointermove', move); removeEventListener('pointerup', up); removeEventListener('pointercancel', up); if (!on) return;
      e.classList.remove('held'); e.style.translate = ''; // The click that ends a drag is not a click on what is under it.
      const eat = (c) => { c.stopPropagation(); c.preventDefault(); }; addEventListener('click', eat, { capture: true }); setTimeout(() => removeEventListener('click', eat, { capture: true }), 50);
      if (free()) { const { u, g, w: W } = cell(), cols = Math.floor((W + g) / (u + g)), [, c] = SIZES[w.size], x = Math.round((parseFloat(e.style.left) - (W - cols * (u + g) + g)) / (u + g)); w.x = Math.max(0, cols - c - x); w.y = Math.max(0, Math.round(parseFloat(e.style.top) / (u + g))); save(); return; }
      if (over) { const list = prefs.widgets, to = list.findIndex((x) => x.id === over.dataset.id); list.splice(list.indexOf(w), 1); list.splice(to, 0, w); over.classList.remove('drop'); save(); }
    };
    addEventListener('pointermove', move); addEventListener('pointerup', up); addEventListener('pointercancel', up);
  });
}
function widgetMenu(w, at) {
  const list = prefs.widgets, i = list.indexOf(w), k = KINDS[w.kind], go = (by) => { prefs.widgets = moved(prefs.widgets, w, by); save(); }, faces = Object.keys(k.faces), sizes = sizesOf(w);
  menu([
    { label: 'Change it', icon: 'settings', run: () => configure(w) },
    faces.length > 1 && { label: `Next face: ${k.faces[faces[(faces.indexOf(w.face) + 1) % faces.length]][0]}`, icon: 'palette', run: () => { w.face = faces[(faces.indexOf(w.face) + 1) % faces.length]; widgets(); save(); } },
    sizes.length > 1 && { label: `Next size: ${SIZES[sizes[(sizes.indexOf(w.size) + 1) % sizes.length]][0].toLowerCase()}`, icon: 'maximize-2', run: () => { w.size = sizes[(sizes.indexOf(w.size) + 1) % sizes.length]; save(); } }, null,
    !free() && i > 0 && { label: 'Move earlier', icon: 'arrow-left', run: () => go(-1) }, !free() && i < list.length - 1 && { label: 'Move later', icon: 'chevron-right', run: () => go(1) },
    { label: 'Make another like it', icon: 'copy', run: () => { const c = { ...structuredClone(w), id: fresh() }; delete c.x; delete c.y; prefs.widgets.splice(prefs.widgets.indexOf(w) + 1, 0, c); save(); } }, { label: 'Add widgets', icon: 'plus', run: gallery }, null,
    { label: 'Remove', icon: 'x', danger: true, run: () => { const was = prefs.widgets.indexOf(w); prefs.widgets = prefs.widgets.filter((x) => x !== w); save(); toast(`${k.name} removed`, { action: 'Undo', run: () => { prefs.widgets.splice(was, 0, w); save(); } }); } }], at);
}

// ---- Choosing and changing ----
/** The widget itself, live, made small enough for a dialog. */
function preview(w, max = 150) {
  const [, c, r] = SIZES[w.size], u = 72, W = c * u + (c - 1) * 12, H = r * u + (r - 1) * 12, e = h('div'), small = h('div', {}, e), box = h('div', { class: 'pv' }, small); dress(e, w); e.setAttribute('inert', ''); e.wide = W; e.high = H;
  const fit = () => { const z = Math.min(1, max / H, ((box.clientWidth || 240) - 24) / W); e.style.scale = z; small.style.width = `${W * z}px`; small.style.height = `${H * z}px`; };
  Object.entries({ width: `${W}px`, height: `${H}px`, 'pointer-events': 'none', 'transform-origin': '0 0' }).forEach(([k, v]) => e.style.setProperty(k, v)); fit();
  // On a further page of the dialog it has no width yet, so it is measured when it first shows.
  let done; new ResizeObserver(() => { if (!box.clientWidth) return; fit(); if (!done) { done = 1; paint(e, w, true); } }).observe(box);
  return box;
}
export function gallery() {
  const add = (kind) => { const k = KINDS[kind], f = Object.keys(k.faces)[0], w = { id: fresh(), kind, face: f, size: sizesOf({ kind, face: f })[0], panel: k.panel || 'paper', ...(k.ink && { ink: k.ink }) }; prefs.widgets.push(w); save(); d.close(); toast(`${k.name} is on your home screen`, { action: 'Change it', run: () => configure(w) }); };
  const all = widgets(), set = h('div', { class: 'wrapseg' }, seg([['', 'As they are'], ...Object.entries(SETS).map(([k, [name]]) => [k, name])], '', (v) => { if (!v) return; const [, s] = SETS[v]; for (const w of all) { w.panel = w.kind === 'note' || w.kind === 'photo' ? w.panel : s.panel; if (w.kind !== 'note') delete w.ink; if (s[w.kind] && KINDS[w.kind].faces[s[w.kind]]) w.face = s[w.kind]; } widgets(); save(); }, 'Dress them all alike'));
  const d = dialog({ title: 'Widgets', wide: true, body: [all.length > 1 && h('div', { style: { 'margin-bottom': '16px' } }, h('p', { class: 'muted small', style: { 'margin-bottom': '6px' } }, 'Dress the ones you have alike'), set),
    h('div', { class: 'gal' }, Object.entries(KINDS).filter(([k]) => may(k)).map(([kind, k]) => h('button', { type: 'button', onclick: () => add(kind) }, preview({ id: 'p', kind, face: Object.keys(k.faces)[0], size: sizesOf({ kind, face: Object.keys(k.faces)[0] }).find((s) => SIZES[s][2] < 3), panel: k.panel || 'paper', ink: k.ink }, 80), h('b', {}, k.name), h('span', { class: 'muted small' }, k.about))))] });
}
export function configure(w) {
  const k = KINDS[w.kind], v = structuredClone(w), prev = h('div', { class: 'pvbig' }), show = () => fill(prev, preview(v, 190)), set = (key) => (x) => { v[key] = x; show(); };
  const more = options(v, show), look = { ...(v.icon || {}), name: k.name }, ic = h('span', { style: { '--s': '34px' } }), drawIcon = () => fill(ic, v.icon === 'none' ? h('span', { class: 'muted' }, 'No icon') : tile({ thing: k.thing, ...v.icon }));
  const title = h('input', { value: v.title || '', maxlength: 40, placeholder: k.name, oninput: (e) => { v.title = e.target.value; show(); } });
  const sizeBox = h('div', { class: 'wrapseg' }), drawSizes = () => fill(sizeBox, seg(sizesOf(v).map((s) => [s, SIZES[s][0]]), v.size, set('size'), 'Size'));
  drawIcon(); drawSizes();
  dialog({ title: k.name, wide: true, body: [prev, more.length > 0 && h('div', { class: 'stack', style: { 'margin-bottom': '14px' } }, more),
    Object.keys(k.faces).length > 1 && h('div', { class: 'field' }, h('span', {}, 'Face'), h('div', { class: 'wrapseg' }, seg(Object.entries(k.faces).map(([f, [name]]) => [f, name]), v.face, (f) => { v.face = f; if (!sizesOf(v).includes(v.size)) v.size = sizesOf(v)[0]; drawSizes(); show(); }, 'Face'))),
    h('div', { class: 'field' }, h('span', {}, 'Size'), sizeBox),
    h('div', { class: 'field' }, h('span', {}, 'Panel'), h('div', { class: 'wrapseg' }, seg(PANELS, v.panel, set('panel'), 'Panel'))),
    h('div', { class: 'field' }, h('span', {}, 'Ink'), h('div', { style: { display: 'flex', gap: '10px', 'align-items': 'center', 'flex-wrap': 'wrap' } }, swatches(Object.entries(INKS).map(([name, [c]]) => [name, c]), v.ink || '', set('ink')), btn('Default', () => { delete v.ink; show(); }))),
    field('Title', title),
    k.thing && h('div', { class: 'line' }, h('span', { class: 'grow' }, 'Icon beside the title'), ic, btn('Change', () => { const x = { ...look, thing: v.icon?.thing || k.thing, ...(v.icon !== 'none' && v.icon) }; dialog({ title: 'Icon', body: iconPicker(x), actions: [{ label: 'No icon', run: (d) => { v.icon = 'none'; drawIcon(); show(); d.close(); } }, { label: 'Use it', main: true, run: () => { v.icon = lookOf(x); drawIcon(); show(); } }] }); }))],
  actions: [{ label: 'Save', main: true, run: () => { const i = prefs.widgets.findIndex((x) => x.id === w.id); if (!v.title) delete v.title; if (v.size !== w.size) { delete v.x; delete v.y; } if (i >= 0) prefs.widgets[i] = v; save(); } }] });
  show();
}
