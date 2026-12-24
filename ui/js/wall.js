// The wallpaper: a scene drawn by the server at this screen's size, following the time of day, or your own pictures.
import { api, link } from './core.js';

const box = () => document.getElementById('wall');
/** Same hours as art/src/lib.rs. */
export const lightAt = (h) => (h >= 5 && h <= 7 ? 'dawn' : h >= 8 && h <= 16 ? 'day' : h >= 17 && h <= 19 ? 'dusk' : 'night');
export const hourOf = (w, day = document.documentElement.dataset.theme === 'paper') => (w.hour === 'theme' ? (day ? 'day' : 'night') : ['dawn', 'day', 'dusk', 'night'].includes(w.hour) ? w.hour : lightAt(new Date().getHours()));
export const sceneUrl = (id, hour, seed, w, h) => link(`scene/${id}?${new URLSearchParams({ hour, seed, w, h })}`);
function shape() { // steps of 64, so a page that is made a little wider keeps its picture
  const k = Math.min(devicePixelRatio || 1, 3), up = (v) => Math.ceil((v * k) / 64) * 64, w = up(innerWidth), h = up(innerHeight), big = Math.max(w, h) / 3200;
  return big > 1 ? [Math.round(w / big), Math.round(h / big)] : [w, h];
}
function url(w) {
  if (w.kind === 'pictures' && w.list?.length) {
    const t = new Date(), n = { hour: Math.floor(t / 36e5), day: Math.floor(t / 864e5) }[w.every] ?? 0;
    return link(`pictures/${w.list[n % w.list.length]}`);
  }
  if (w.kind === 'plain') return null;
  return sceneUrl(w.id || 'harbour', hourOf(w), w.seed || 1, ...shape());
}
/** The wall in small: 32 by 20 spots, cut the way the screen cuts the picture. */
let map = null; const COLS = 32, ROWS = 20;
function judge(img) {
  try {
    const c = document.createElement('canvas'), x = c.getContext('2d', { willReadFrequently: true }), W = img.naturalWidth, H = img.naturalHeight, k = Math.min(W / innerWidth, H / innerHeight), w = innerWidth * k, h = innerHeight * k;
    c.width = COLS; c.height = ROWS; x.drawImage(img, (W - w) / 2, (H - h) / 2, w, h, 0, 0, COLS, ROWS); map = x.getImageData(0, 0, COLS, ROWS).data;
    const ink = `rgb(${map[4]},${map[5]},${map[6]})`; document.documentElement.style.setProperty('--wall-ink', ink); tone();
    try { localStorage.setItem('praxel-wall', JSON.stringify([ink, document.documentElement.dataset.wall, document.documentElement.dataset.sky])); } catch { /* private mode */ }
  } catch { /* a picture that cannot be read keeps the last answer */ }
}
const lum = (v) => { v /= 255; return v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; };
/** How well light and dark letters stand out from the wall on these places, as the logarithm of their contrast. */
function weigh(rects) {
  const dim = 1 - (last?.dim || 0) / 100, at = new Set(), spot = (v, n) => Math.min(n - 1, Math.max(0, Math.floor(v * n))); let light = 0, dark = 0;
  for (const r of rects) for (const v of r.height > 60 ? [.15, .5, .85] : [.5]) for (let q = 0; q <= 1; q += Math.min(.5, innerWidth / COLS / r.width)) at.add(spot((r.top + r.height * v) / innerHeight, ROWS) * COLS + spot((r.left + r.width * q) / innerWidth, COLS));
  if (!at.size) for (let y = 1; y < 13; y++) for (let x = 0; x < 20; x++) at.add(y * COLS + x);
  for (const i of at) { const y = .2126 * lum(map[i * 4] * dim) + .7152 * lum(map[i * 4 + 1] * dim) + .0722 * lum(map[i * 4 + 2] * dim); light += Math.log(1.05 / (y + .05)); dark += Math.log((y + .05) / .068); }
  return [light / at.size, dark / at.size];
}
/** Is the wall light or dark there? "lean" prefers light letters. */
const side = (rects, lean) => { const [light, dark] = weigh(rects); return dark > light + lean ? 'light' : 'dark'; };
/** Text on the wall takes the colour that reads better where it stands. */
export function tone() {
  if (!map) return;
  const d = document.documentElement.dataset, lean = d.os ? .22 : 0, of = (s) => [...document.querySelectorAll(s)].map((e) => [e, e.getBoundingClientRect()]).filter(([, r]) => r.width), rects = (l) => l.map(([, r]) => r);
  const names = of('#home .icons .app>.name'), time = of('#home .now');
  d.wall = side(rects(time.length ? time : names), lean); // letters with an edge read better when they are the light part
  d.sky = side(rects(of('#bar')), .22);
  // A bright sky above a dark field: the names of one row share an ink, unless it would be lost behind one of them. Each widget without a panel has its own.
  const rows = []; for (const n of names) { const r = rows.find((x) => Math.abs(x[0][1].top - n[1].top) < 6); if (r) r.push(n); else rows.push([n]); }
  for (const l of rows) {
    const on = side(rects(l), lean);
    for (const [e, r] of l) { const [light, dark] = weigh([r]), [mine, other] = on === 'dark' ? [light, dark] : [dark, light]; e.parentElement.dataset.on = mine < .95 && other > mine + .5 ? (on === 'dark' ? 'light' : 'dark') : on; }
  }
  for (const [e, r] of of('#home .widget.p-bare')) e.dataset.on = side([r], lean);
}
document.addEventListener('pages', () => requestAnimationFrame(tone));
document.addEventListener('turn', (e) => { if (e.target.closest?.('#home')) tone(); }); // the names of the next page, before they are seen
let last = null, shown = '';
export function hang(w, now) {
  last = w; const b = box(), u = url(w);
  b.style.setProperty('--dim', String((w.dim || 0) / 100));
  if (!u) { shown = ''; b.replaceChildren(); const c = /^#[0-9a-f]{6}$/i.test(w.ink || '') ? w.ink : '#2C5648'; document.documentElement.style.setProperty('--wall-ink', c); const p = [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16)); map = Uint8ClampedArray.from({ length: COLS * ROWS * 4 }, (_, i) => p[i % 4] ?? 255); tone(); return; }
  if (u === shown) { const i = [...b.querySelectorAll('img')].at(-1); if (i?.complete && i.naturalWidth) judge(i); return; } // the last one: while they change, the old picture is still there
  shown = u;
  const img = new Image(); img.alt = ''; img.decoding = 'async';
  img.onload = () => { if (shown !== u) return; if (now || !b.childElementCount) img.style.animation = 'none'; judge(img); b.append(img); const old = [...b.children].slice(0, -1); setTimeout(() => old.forEach((x) => x.remove()), 1000); };
  img.onerror = () => { if (shown === u && w.kind !== 'scene') { shown = ''; hang({ ...w, kind: 'scene', id: w.id || 'harbour' }); } };
  img.src = u;
}
let wait;
addEventListener('resize', () => { clearTimeout(wait); wait = setTimeout(() => last && hang(last), 700); });
setInterval(() => { if (last && !document.hidden) hang(last); }, 60000);
document.addEventListener('visibilitychange', () => { if (!document.hidden && last) hang(last); });
/** The scenes the server can draw, once. */
let list; export const scenes = () => (list ??= api('scenes').catch((e) => { list = null; throw e; }));
