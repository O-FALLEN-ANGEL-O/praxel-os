// Small foundation: DOM builder, API client, dialogs, menus, toasts, formatting.
import { fit } from './pages.js';
import { zoom, spot } from './zoom.js';
import { thing, isDrawn, glyph } from './art.js';
import { setKey, dropKey, mine, link } from './key.js';
import { joins, quits, slides, gone, towards } from './motion.js';
export { tile, thing } from './art.js';
export { dropKey, mine, link } from './key.js';

/** Build an element. Text always goes in as text, never as HTML. */
export function h(tag, props = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(props || {})) {
    if (v == null || v === false) continue;
    if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else if (k === 'style' && typeof v === 'object') for (const [p, x] of Object.entries(v)) e.style.setProperty(p, x);
    else if (k in e && !['list', 'form', 'type'].includes(k) && typeof v !== 'string') e[k] = v;
    else if (k === 'value') e.value = v;
    else e.setAttribute(k, v === true ? '' : v);
  }
  add(e, kids);
  return e;
}
export function add(e, kids) {
  for (const k of [kids].flat(9)) if (k != null && k !== false) e.append(k.nodeType ? k : String(k));
  return e;
}
export function fill(e, ...kids) { e.replaceChildren(); return add(e, kids); }
export function icon(name, cls = '') {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('class', `i ${cls}`);
  s.setAttribute('aria-hidden', 'true');
  s.dataset.i = name;
  s.innerHTML = glyph(name); // drawings from this program, or numbers and path letters from the owner's pack
  return s;
}
export const color = (c) => (/^#[0-9a-f]{6}$/i.test(c || '') ? c : '#E3A136');
export const btn = (label, onclick, o = {}) => h('button', { type: 'button', class: `btn ${o.kind || ''}`, onclick, disabled: o.disabled }, o.icon && icon(o.icon), label);
export const ib = (name, label, onclick, o = {}) => h('button', { type: 'button', class: `ib ${o.class || ''}`, title: label, 'aria-label': label, onclick, disabled: o.disabled }, icon(name));
export const isPhone = () => matchMedia('(max-width:819px),(max-height:500px)').matches;

// ---- API ----
export class ApiErr extends Error { constructor(status, msg) { super(msg); this.status = status; } }
/** stay: a small message that arrives also when the page is closed right after. */
export async function api(path, { method, body, raw, signal, stay } = {}) {
  let r; const head = mine(), sent = raw ?? (body !== undefined ? JSON.stringify(body) : undefined);
  try {
    r = await fetch(`/api/${path}`, {
      method: method || (body !== undefined || raw ? 'POST' : 'GET'), signal, keepalive: !!stay && (sent?.length || 0) < 2e4, // browsers take 64 KB of these at most
      headers: { ...head, ...(body !== undefined && { 'content-type': 'application/json' }) },
      body: sent,
    });
  } catch (e) {
    if (e.name === 'AbortError') throw e;
    throw new ApiErr(0, 'Your server is not answering. Check your connection');
  }
  const data = await r.json().catch(() => ({}));
  if (r.ok) { if (data.key && path.startsWith('auth/')) setKey(data.key); return data; }
  // A late answer to a question from before says nothing about the sign-in of now.
  if (r.status === 401 && !path.startsWith('auth/') && head['x-praxel'] === mine()['x-praxel']) document.dispatchEvent(new Event('signed-out'));
  throw new ApiErr(r.status, data.error || (r.status === 413 ? 'That is too large' : `The server answered with error ${r.status}`));
}
/** Sends a file and says how far it is. The browser streams it, so its size does not matter. When the door came down in between, it waits until the same person is back. */
export async function sendFile(path, file, onprogress) {
  for (let k; ;) try { k = mine()['x-praxel']; return await sendOnce(path, file, onprogress); } catch (e) {
    // The server turns a file away before it has all of it, and a browser may call that a broken connection. So this asks.
    if (e.status !== 401 && (e.status || !await api('me').then(() => false, (x) => x.status === 401))) throw e;
    const now = mine()['x-praxel']; if (now !== '1' && now !== k) continue; const back = new Promise((f) => document.addEventListener('signed-in', f, { once: true })); document.dispatchEvent(new Event('signed-out')); await back;
  }
}
function sendOnce(path, file, onprogress) {
  return new Promise((ok, no) => {
    const x = new XMLHttpRequest(), read = () => { try { return JSON.parse(x.responseText); } catch { return {}; } };
    x.open('POST', `/api/${path}`);
    for (const [k, v] of Object.entries(mine())) x.setRequestHeader(k, v);
    x.upload.onprogress = (e) => onprogress(e.loaded, e.total);
    x.onload = () => (x.status < 300 ? ok(read()) : no(new ApiErr(x.status, read().error || 'The upload failed')));
    x.onerror = () => no(new Error('The upload was interrupted'));
    x.send(file);
  });
}
export const q = (o) => new URLSearchParams(Object.entries(o).filter(([, v]) => v != null && v !== '')).toString();

// ---- Messages ----
/** One that comes by itself (wait) stays back while a dialog is open. The answer to something you just did does not. */
export function toast(text, o = {}) {
  const over = o.wait && [...document.querySelectorAll('dialog[open]')].at(-1);
  if (over) { over.addEventListener('close', () => toast(text, o), { once: true }); return; }
  let from; // where the keyboard was before it came in here
  const t = h('div', { class: `toast ${o.bad ? 'bad' : ''}`, onfocusin: (e) => { if (!t.contains(e.relatedTarget)) from = e.relatedTarget; } }, o.bad && icon('triangle-alert'), h('span', {}, text),
    [o.action && [o.action, o.run], ...(o.more || [])].map((a) => a && h('button', { type: 'button', onclick: (e) => {
      const box = t.parentElement; quits(t); if (!e.detail) (box?.querySelector('.toast:not(.quits) button') || from)?.focus({ preventScroll: true }); a[1](); // no detail: pressed with a key
    } }, a[0])));
  joins(lift(), t);
  /** Not from under a mouse, nor while the keyboard is in it. */
  const end = () => { if (t.matches(':hover,:focus-within')) setTimeout(end, 1000); else quits(t); };
  if (!o.stay) setTimeout(end, o.more ? 14000 : o.action ? 8000 : o.bad ? 7000 : 3000);
}
/** Puts the place for messages above everything. While a dialog is open, only what is inside it can be pressed or
    read aloud, so the messages move into it, and out again when it closes. */
export function lift() {
  const box = document.getElementById('toasts'), to = [...document.querySelectorAll('dialog[open]')].at(-1) || document.body;
  if (box.parentElement !== to) to.append(box);
  if (box.showPopover) { box.popover = 'manual'; if (box.matches(':popover-open')) box.hidePopover(); box.showPopover(); }
  return box;
}
/** Browsers keep their clipboard for https and localhost. On any other address the older way still works. */
export async function copyText(text, said = 'Copied') {
  const old = () => {
    const back = document.activeElement, t = h('textarea', { readonly: true, value: text, class: 'sr', tabindex: -1, 'aria-hidden': 'true' }); let ok = false;
    (back?.closest('dialog,[popover]') || document.body).append(t); t.select(); t.setSelectionRange(0, text.length); // outside an open dialog nothing can be selected
    try { ok = document.execCommand('copy'); } catch { /* said below */ }
    t.remove(); back?.focus({ preventScroll: true }); return ok;
  };
  let ok; if (navigator.clipboard) try { await navigator.clipboard.writeText(text); ok = true; } catch { ok = old(); } else ok = old();
  if (!ok) toast('This browser does not allow copying. Select the text instead', { bad: true }); else if (said) toast(said);
}
export const oops = (e) => { if (e?.name !== 'AbortError') toast(e?.message || String(e), { bad: true }); };
/** Run an action from a control: disables it while working and reports failure. */
export async function doing(ctl, fn) {
  if (ctl) ctl.disabled = true;
  try { return await fn(); } catch (e) { oops(e); } finally { if (ctl) ctl.disabled = false; }
}
/** Takes a closed dialog away, but not the messages in it. The search box goes at once: it may be asked for again. */
export function shut(d) { if (d.querySelector('#toasts')) lift(); if (d.id) d.remove(); else gone(d); }
let ids = 0;
/** hold: a click beside it does not close it, because what it says is said only once. */
export function dialog({ title, body, actions = [], wide, onclose, cancel = true, hold }) {
  const id = `d${++ids}`;
  const d = h('dialog', { class: wide ? 'wide' : '', 'aria-labelledby': id, closedby: hold ? 'closerequest' : 'any' });
  const err = h('p', { class: 'danger-t small', role: 'alert' });
  const box = h('div', { class: 'dbody' }, body); let pages;
  const form = h('form', { class: 'in', onsubmit: async (e) => {
    e.preventDefault();
    const a = actions.find((x) => x.main);
    if (!a) return d.close();
    const b = form.querySelector('.main-act');
    b.disabled = true; err.textContent = '';
    try { if ((await a.run()) !== false) { d.dataset.over = 'on'; d.close(); } } catch (x) { err.textContent = x.message; pages?.run(); } finally { b.disabled = false; }
  } },
    h('h1', { id }, title), box, err,
    h('div', { class: 'acts' }, cancel && h('button', { type: 'button', class: 'btn plain', onclick: () => d.close(), autofocus: actions.some((a) => a.kind === 'danger') }, actions.length ? 'Cancel' : 'Close'),
      actions.map((a) => h('button', { type: a.main ? 'submit' : 'button', class: `btn ${a.kind || (a.main ? 'primary' : '')} ${a.main ? 'main-act' : ''}`, onclick: a.main ? null : () => a.run(d) }, a.label))));
  d.append(form);
  d.addEventListener('close', () => { shut(d); onclose?.(); });
  if (!hold && !('closedBy' in HTMLDialogElement.prototype)) {
    const out = (e) => { const r = d.getBoundingClientRect(); return e.clientX < r.left || e.clientX > r.right || e.clientY < r.top || e.clientY > r.bottom; };
    let down = false;
    d.addEventListener('pointerdown', (e) => { down = e.target === d && out(e); });
    d.addEventListener('pointerup', (e) => { if (down && e.target === d && out(e)) d.close(); });
  }
  document.body.append(d); d.style.setProperty('--from', towards()); // it comes from there and goes back there
  d.showModal(); lift();
  // The title and the buttons stay in view; a long form gets pages between them.
  pages = fit(box, { limit: () => Math.max(110, parseFloat(getComputedStyle(d).maxHeight) * (d.getBoundingClientRect().height / d.offsetHeight || 1) - form.getBoundingClientRect().height + box.getBoundingClientRect().height - (d.offsetHeight - d.clientHeight) - 1) });
  return d;
}
export const confirm = (title, text, label, run, kind = 'danger') => dialog({ title, body: h('p', { class: 'muted' }, text), actions: [{ label, kind, main: true, run }] });
export function field(label, input, help) { return h('label', { class: 'field' }, h('span', {}, label), input, help && h('small', {}, help)); }
export function ask(title, label, value, run, action = 'Save') {
  const i = h('input', { value: value || '', required: true, autofocus: true, autocapitalize: 'off', spellcheck: false });
  dialog({ title, body: field(label, i), actions: [{ label: action, main: true, run: () => run(i.value.trim()) }] });
  const dot = i.value.lastIndexOf('.');
  i.setSelectionRange(0, dot > 0 ? dot : i.value.length);
}
/** The list with x moved by so many places. It looks where x is now: the list may be another one since the menu opened. */
export const moved = (l, x, by) => { const at = l.indexOf(x), o = l.filter((y) => y !== x); if (at >= 0) o.splice(at + by, 0, x); return o; };
/** items: {label, icon, run, danger, off, on, keys} or null for a divider. `on` marks the one in use. */
export const menuRows = (items, shut) => items.filter((x) => x || x === null).filter((x, i, a) => x || (i && a[i - 1] && a[i + 1])).map((x) => (x === null ? h('hr')
  : h('button', { type: 'button', role: x.on == null ? 'menuitem' : 'menuitemradio', 'aria-checked': x.on == null ? null : String(!!x.on), class: x.danger ? 'danger-t' : '', disabled: x.off, onclick: () => { shut(); x.run(); } }, x.face || x.icon && icon(x.icon), h('span', { class: 'grow' }, x.label), x.keys && h('kbd', {}, x.keys))));
/** at: event or element. */
export function menu(items, at, content) {
  document.querySelector('.pop')?.remove();
  const m = h('div', { class: `pop ${content ? 'panel' : 'menu'}`, role: content ? null : 'menu' }); add(m, content || menuRows(items, () => m.hidePopover()));
  m.popover = 'auto';
  document.body.append(m);
  const z = zoom(), W = innerWidth / z, H = innerHeight / z, from = at instanceof Element ? spot(at) : { left: at.clientX / z, right: at.clientX / z, top: at.clientY / z, bottom: at.clientY / z };
  m.showPopover();
  if (content) fit(content, { limit: () => { const c = getComputedStyle(m); return (parseFloat(c.maxHeight) - parseFloat(c.paddingTop) - parseFloat(c.paddingBottom) - m.offsetHeight + m.clientHeight) * (m.getBoundingClientRect().height / m.offsetHeight || 1); } }); // a panel turns pages too, it does not scroll
  const { offsetWidth: w, offsetHeight: t } = m;
  const right = at instanceof Element && from.left + w > W - 8;
  const y = from.bottom + 4 + t > H - 8 ? Math.max(8, from.top - t - 4) : from.bottom + 4;
  m.style.left = `${Math.max(8, Math.min(right ? from.right - w : from.left, W - w - 8))}px`;
  m.style.top = `${y}px`; slides(m, y < from.top ? 9 : -9);
  m.addEventListener('beforetoggle', (e) => { if (e.newState === 'closed') m.classList.replace('pop', 'popped'); }); // it only looks as if it were still there
  m.addEventListener('toggle', (e) => { if (e.newState === 'closed') setTimeout(() => gone(m)); });
  if (!content) {
    m.addEventListener('keydown', (e) => {
      const b = [...m.querySelectorAll('button:not(:disabled)')], i = b.indexOf(document.activeElement);
      const to = { ArrowDown: b[(i + 1) % b.length], ArrowUp: b.at(i - 1), Home: b[0], End: b.at(-1) }[e.key];
      if (to) { e.preventDefault(); to.focus(); }
    });
    if (!matchMedia('(pointer:coarse)').matches) m.querySelector('button')?.focus();
  }
  return m;
}
/** Right-click on a computer, long press on a touch screen. */
export function onMenu(e, fn) {
  let t, x, y;
  e.addEventListener('contextmenu', (v) => { v.preventDefault(); clearTimeout(t); fn(v); });
  e.addEventListener('pointerdown', (v) => {
    if (v.pointerType !== 'touch') return;
    [x, y] = [v.clientX, v.clientY];
    t = setTimeout(() => {
      navigator.vibrate?.(12);
      // The finger lifting would otherwise also count as a tap on the icon.
      e.addEventListener('click', (c) => { c.preventDefault(); c.stopImmediatePropagation(); }, { capture: true, once: true });
      fn(v);
    }, 480);
  });
  e.addEventListener('pointermove', (v) => { if (Math.hypot(v.clientX - x, v.clientY - y) > 8) clearTimeout(t); });
  for (const n of ['pointerup', 'pointercancel']) e.addEventListener(n, () => clearTimeout(t));
}

// ---- States and pieces ----
export const loading = () => h('div', { class: 'sk', role: 'status', 'aria-label': 'Loading' }, h('i'), h('i'), h('i'));
/** An empty place says what belongs here and how to start. `what` is a drawn thing or, failing that, a line icon. */
export const empty = (what, title, text, ...acts) => h('div', { class: 'empty' }, isDrawn(what) ? thing(what) : icon(what), h('h2', {}, title), text && h('p', {}, text), acts);
/** Something failed: what happened, and one way on. Without a connection the picture is a pulled plug. */
export const problem = (e, retry) => { const x = empty(e.status ? 'broken' : 'unplugged', e.status ? 'This did not load' : 'No answer from your server', e.status ? e.message : 'Either this device is offline or the server is. Nothing you did is lost.', retry && btn('Try again', retry, { icon: 'refresh-cw' })); x.classList.add('failed'); return x; };
/** A command or an address to take along. `what` is what the button copies. */
export const codeBox = (text, what) => h('div', { class: 'cmd1' }, h('pre', {}, text), ib('copy', `Copy ${what}`, () => copyText(text)));
export const note = (text, kind = '') => h('div', { class: `note ${kind}` }, icon(kind ? 'triangle-alert' : 'info'), h('div', { class: 'grow' }, text));
/** Show loading, then content or an error with a retry. */
export async function load(box, get, draw) {
  if (!box.childElementCount) fill(box, loading());
  try { const d = await get(); if (box.isConnected) fill(box, draw(d)); return d; } catch (e) { if (e.status !== 401) fill(box, problem(e, () => { fill(box); load(box, get, draw); })); }
}
export function seg(options, value, pick, label) {
  const mark = (v) => all.forEach((b, i) => b.setAttribute('aria-pressed', String(options[i][0] === v)));
  const all = options.map(([k, l]) => h('button', { type: 'button', onclick: () => { mark(k); pick(k); } }, l)); mark(value);
  return h('div', { class: 'seg', role: 'group', 'aria-label': label }, all);
}

// ---- Formatting ----
export function bytes(n) {
  if (!(n > 0)) return '0 B';
  const i = Math.min(5, Math.floor(Math.log2(n) / 10)), v = n / 1024 ** i;
  return `${v >= 100 || i === 0 ? Math.round(v) : v.toFixed(1)} ${['B', 'KB', 'MB', 'GB', 'TB', 'PB'][i]}`;
}
export function dur(s) {
  const d = Math.floor(s / 86400), hr = Math.floor(s / 3600) % 24, m = Math.floor(s / 60) % 60;
  return d ? `${d}d ${hr}h` : hr ? `${hr}h ${m}m` : m ? `${m}m` : `${Math.floor(s)}s`;
}
/** The same in whole words, for headings: "15 minutes ago". */
export const agoLong = (t) => { const s = Date.now() / 1000 - t; const [n, u] = s < 3600 ? [s / 60, 'minute'] : s < 86400 ? [s / 3600, 'hour'] : [s / 86400, 'day']; return s < 45 ? 'just now' : new Intl.RelativeTimeFormat('en', { numeric: 'auto' }).format(-Math.max(1, Math.floor(n)), u); };
export const ago = (t) => { const s = Date.now() / 1000 - t; return s < 45 ? 'just now' : s < 86400 * 7 ? `${dur(s).split(' ')[0]} ago` : new Date(t * 1000).toLocaleDateString(); };
export const when = (t) => new Date(t * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short', hour12: document.documentElement.dataset.clock !== '24' });
export const base = (p) => p.split('/').filter(Boolean).pop() || '/';
export const parent = (p) => p.replace(/\/[^/]+\/?$/, '') || '/';
export const join = (d, n) => `${d === '/' ? '' : d}/${n}`;
