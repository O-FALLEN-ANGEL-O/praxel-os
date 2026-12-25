// Every icon comes from here: six drawn packs, the pack the owner added, and whatever they chose for a single one.
import { OBJECTS } from './art/objects.js';
import { THINGS } from './art/things.js';
import { ICONS } from './icons.js';
import { prefs } from './prefs.js';
import { pixels } from './art/pixels.js';
import { link } from './key.js';
import { iconOf, signOf, fileOf, inky, dress, shapes, drawWith } from './kit.js';

export { OBJECTS, THINGS };
export const PACKS = {
  objects: ['Objects', 'Drawn things, each with its own shape'],
  tiles: ['Tiles', 'The same things on coloured tiles'],
  stickers: ['Stickers', 'The same things, cut out with a paper edge'],
  plates: ['Plates', 'One sign on a painted plate'],
  lines: ['Lines', 'Only the sign, nothing around it'],
  pixels: ['Pixels', 'Few colours and 32 dots a side'],
};
/** Body and shade of every ink an icon or a widget can be printed in. */
export const INKS = {
  marigold: ['#E3A136', '#B87A22'], brick: ['#C24A32', '#8F3222'], clay: ['#D9855B', '#AF6240'], blush: ['#EBB99A', '#C98F6E'], straw: ['#E8CF9A', '#C2A25C'],
  moss: ['#7E8F55', '#5E6D3C'], pine: ['#3F7461', '#2C5648'], sea: ['#3C7D9C', '#23607E'], sky: ['#8DB9C6', '#64939F'], steel: ['#93A1A3', '#6B797D'], slate: ['#5E6E76', '#43525A'], umber: ['#7A5242', '#5A3A2E'], chalk: ['#FBF6EA', '#D8CDB4'], ink: ['#36444B', '#1D2529'],
};
const INK = '#1D2529', CHALK = '#FBF6EA';
const rgb = (x) => [1, 3, 5].map((i) => parseInt(x.slice(i, i + 2), 16));
export const mix = (a, b, t) => `#${rgb(a).map((v, i) => Math.round(v + (rgb(b)[i] - v) * t).toString(16).padStart(2, '0')).join('')}`;
export const bright = (x) => { const c = rgb(x).map((v) => v / 255).map((v) => (v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4)); return .2126 * c[0] + .7152 * c[1] + .0722 * c[2]; };
export const contrast = (a, b) => { const [x, y] = [bright(a), bright(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
/** Chalk or ink, whichever is easier to read on this colour. */
export const onto = (c, light = CHALK, dark = INK) => (contrast(light, c) >= contrast(dark, c) ? light : dark);
const isHex = (c) => /^#[0-9a-f]{6}$/i.test(c || '');
/** Two colours for any choice: an ink's name, a colour, or an old pair of colours. */
export function pair(v) {
  if (Object.hasOwn(INKS, v || '')) return INKS[v];
  if (isHex(v)) return [v, mix(v, INK, .34)];
  return null;
}
/** The ink closest to a brand's colour, so a shelf of apps keeps to one palette. */
function near(c) {
  if (!isHex(c)) return INKS.straw;
  const [r, g, b] = rgb(c); let best = INKS.straw, d = 1e9;
  for (const k of ['marigold', 'brick', 'clay', 'straw', 'moss', 'pine', 'sea', 'sky', 'steel', 'blush']) { const x = rgb(INKS[k][0]), e = (x[0] - r) ** 2 + 1.3 * (x[1] - g) ** 2 + (x[2] - b) ** 2; if (e < d) { d = e; best = INKS[k]; } }
  return best;
}

// The brand marks are many, so they load when the first app from the store is drawn.
const lib = { BRANDS: null }, late = []; let asked = false;
function need() {
  if (asked) return; asked = true;
  import('./art/brands.js').then((m) => { lib.BRANDS = m.BRANDS; for (const f of late.splice(0)) f(); }).catch(() => {});
}
const house = (name) => (Object.hasOwn(ICONS, name || '') ? ICONS[name] : ICONS.package);
/** The line sign with this name, or the one the owner's pack has for it. */
export const glyph = (name) => shapes(signOf(name)) || house(name);
const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));

const SHAPES = {
  square: 'M10 4h44q6 0 6 6v44q0 6-6 6H10q-6 0-6-6V10q0-6 6-6z',
  round: 'M32 4a28 28 0 1 1 0 56a28 28 0 1 1 0-56z',
  arch: 'M4 60V31a28 27 0 0 1 56 0V60z',
  cut: 'M15 4h34l11 11v34L49 60H15L4 49V15z',
  soft: 'M17 4h30q13 0 13 13v30q0 13-13 13H17Q4 60 4 47V17Q4 4 17 4z',
  squircle: 'M32 3.5C53.5 3.5 60.5 10.5 60.5 32S53.5 60.5 32 60.5 3.5 53.5 3.5 32 10.5 3.5 32 3.5z',
};
export const PLATES = Object.keys(SHAPES);
let grads = 0;
/** A plain plate, a little lighter above, as other systems have it. */
function sheet(inner, [a, b]) {
  const d = SHAPES[prefs.plate] || SHAPES.soft, id = `g${++grads}`, on = onto(a, '#FFFFFF', INK);
  return `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="${mix(a, '#FFFFFF', .1)}"/><stop offset="1" stop-color="${mix(a, b, .5)}"/></linearGradient><path d="${d}" fill="url(#${id})"/>${inner(on)}`;
}
/** A drawn thing on a pale tile. */
const onTile = (art, [a]) => sheet(() => `<g transform="translate(11.2 11.2) scale(.65)">${art}</g>`, [mix(a, '#FFFFFF', .74), mix(a, '#FFFFFF', .3)]);
const large = (d) => (c) => `<g transform="translate(15.2 15.2) scale(1.4)"><path fill="${c}" d="${d}"/></g>`;
/** The mark of a brand in its own colour, on white. */
const branded = (m) => { let c = m[0]; while (contrast(c, '#FFFFFF') < 2.6) c = mix(c, INK, .2); return sheet(() => large(m[1])(c), ['#FFFFFF', '#DDE2E6']); };
function plate(inner, [a, b]) {
  if (prefs.os) return sheet(inner, [a, b]);
  const d = SHAPES[prefs.plate] || SHAPES.square, on = onto(a);
  return `<path d="${d}" fill="${INK}" stroke="${INK}" stroke-width="3" stroke-linejoin="round"/><path d="${d}" fill="${b}"/><path d="${d}" fill="${a}" transform="translate(.9 .6) scale(.972 .93)"/><path d="${d}" fill="none" stroke="${mix(a, on, .5)}" stroke-width="1.7" transform="translate(5.2 4.8) scale(.838 .8)"/>${inner(on)}`;
}
const onPlate = (inner) => (c) => `<g transform="translate(14.6 12.6) scale(1.45)" fill="none" color="${c}" stroke="${c}" stroke-width="2.1" stroke-linecap="square" stroke-linejoin="miter">${inner}</g>`;
const alone = (inner) => `<g transform="translate(9 11) scale(1.95)" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="square" stroke-linejoin="miter">${inner}</g>`;
const word = (t, x, y, size, c) => `<text x="${x}" y="${y}" text-anchor="middle" font-family="Barlow Condensed,Arial Narrow,sans-serif" font-weight="600" font-size="${size}" fill="${c}">${esc(t)}</text>`;
const letters = (t) => { const w = String(t || '?').trim(); const p = w.split(/[\s-]+/).filter(Boolean); return p.length > 1 ? (p[0][0] + p[1][0]).toUpperCase() : w.slice(0, 2).replace(/^./, (c) => c.toUpperCase()); };
const isEmoji = (t) => /\p{Extended_Pictographic}/u.test(t || '');
function mark(id, name) {
  if (!lib.BRANDS) need();
  const m = lib.BRANDS && Object.hasOwn(lib.BRANDS, id) ? lib.BRANDS[id] : null;
  if (!m) return word(letters(name), 32, 48, 20, INK);
  let c = m[0]; while (contrast(c, CHALK) < 3.2) c = mix(c, INK, .2);
  return `<g transform="translate(23 32) scale(.75)"><path fill="${c}" d="${m[1]}"/></g>`;
}
const short = (id) => String(id || '').replace(/^(app|plugin|link)-/, '');
/** The drawing of an app goes by its id, or by `like` in its app.json. */
const kin = (a) => { const l = a.like || a.docker?.like; return l && drawn(l) ? l : short(a.id); };
const HOSTS = [['github.com', 'github'], ['gitlab', 'gitlab'], ['youtube', 'youtube'], ['mail.google', 'gmail'], ['drive.google', 'googledrive'], ['wikipedia', 'wikipedia'], ['reddit', 'reddit'], ['whatsapp', 'whatsapp'], ['telegram', 'telegram'], ['cloudflare', 'cloudflare'], ['oracle', 'oracle'], ['claude.ai', 'claude'], ['openai', 'openai'], ['stackoverflow', 'stackoverflow'], ['spotify', 'spotify'], ['netflix', 'netflix'], ['instagram', 'instagram'], ['linkedin', 'linkedin'], ['ycombinator', 'ycombinator']];
const brandOf = (url) => { try { const u = new URL(url).hostname; return HOSTS.find(([k]) => u.includes(k))?.[1]; } catch { return null; } };
/** Which drawn thing stands for an old icon name, for lists that only know that. */
const AS = { folder: 'folder', file: 'file', 'file-text': 'text', archive: 'archive', terminal: 'terminal', server: 'servers', boxes: 'containers', box: 'box', package: 'box', globe: 'globe', link: 'link', image: 'image', download: 'updates', settings: 'settings', sparkles: 'ai', music: 'audio', video: 'video', calendar: 'calendar', users: 'people', shield: 'network', store: 'store', activity: 'monitor', history: 'activity', clock: 'schedule', rocket: 'projects', bell: 'bell', search: 'search', trash: 'trash', 'layout-grid': 'launcher', 'hard-drive': 'disk', cog: 'services' };
/** Is there a drawing with this name (or one that stands for this line icon)? */
export const isDrawn = (n) => !!(drawn(n) || drawn(AS[n]));
/** The ink of each built-in app when icons are painted plates. */
const HOUSE = { files: 'marigold', terminal: 'ink', monitor: 'sea', store: 'brick', containers: 'clay', services: 'steel', network: 'pine', updates: 'moss', schedule: 'marigold', servers: 'slate', activity: 'umber', backups: 'pine', people: 'sea', domains: 'brick', projects: 'clay', ai: 'blush', settings: 'steel', music: 'brick', library: 'umber', reader: 'moss', typewriter: 'marigold', start: 'brick', calc: 'pine', launcher: 'ink' };
/** Behind a drawn thing another colour than its own reads better. */
const TILE = { files: 'sky', terminal: 'steel', store: 'straw', monitor: 'sky', containers: 'sky', backups: 'straw', settings: 'sky', schedule: 'sky', typewriter: 'sky', services: 'straw', servers: 'sky', activity: 'straw', projects: 'sky', people: 'blush', domains: 'sky', network: 'moss', updates: 'straw', ai: 'sky', start: 'straw', calc: 'straw', launcher: 'chalk' };
const drawn = (n) => (Object.hasOwn(OBJECTS, n || '') ? OBJECTS[n] : Object.hasOwn(THINGS, n || '') ? THINGS[n] : null);

function markup(a, pack) {
  const id = kin(a), ink = pair(a.ink), shop = a.docker || a.shop || (a.id && !/^plugin-/.test(a.id) && !drawn(id) && !a.link && !AS[a.icon]);
  if (a.sign) return isEmoji(a.sign) ? `<text x="32" y="51" font-size="50" text-anchor="middle">${esc(a.sign)}</text>` : plate((c) => word(a.sign, 32, a.sign.length > 2 ? 40 : 43, a.sign.length > 2 ? 23 : 34, c), ink || near(a.colors?.[0]));
  const g = a.sample ? house : glyph; // the samples in Settings show what comes with PraxelOS
  if (pack === 'lines') return alone(g(a.icon));
  if (pack === 'plates') return plate(onPlate(g(a.icon)), ink || pair(HOUSE[id]) || near(a.colors?.[0]));
  if (pack === 'tiles') {
    const b = a.brand || (a.link ? brandOf(a.url || a.link.url) : shop ? id : null), mine = drawn(id) || (!shop && !a.link && drawn(AS[a.icon])); if (b && !mine && !lib.BRANDS) need();
    if (mine) return onTile(mine, ink || INKS[TILE[id] || HOUSE[id]] || INKS.sky);
    const m = b && lib.BRANDS && Object.hasOwn(lib.BRANDS, b) ? lib.BRANDS[b] : null; if (m && !ink) return branded(m);
    return sheet(m ? large(m[1]) : a.link || shop ? (c) => word(letters(a.name || id), 32, 43, 32, c) : onPlate(g(a.icon)), ink || near(a.colors?.[0]));
  }
  const name = a.thing || (drawn(id) ? id : null) || (a.link ? null : shop ? 'box' : AS[a.icon]);
  if (name === 'box' && OBJECTS.box) return OBJECTS.box + (a.brand ? mark(a.brand, a.name) : mark(id, a.name || id));
  if (name && drawn(name)) return drawn(name);
  // A website: an enamel sign with its mark
  const b = a.brand || brandOf(a.url || a.link?.url); if (b && !lib.BRANDS) need();
  const m = b && lib.BRANDS && Object.hasOwn(lib.BRANDS, b) ? lib.BRANDS[b] : null;
  if (!m && !a.link) return plate(onPlate(glyph(a.icon)), ink || near(a.colors?.[0]));
  return plate(m ? (c) => `<g transform="translate(15.6 13.4) scale(1.36)"><path fill="${c}" d="${m[1]}"/></g>` : (c) => word(letters(a.name), 32, 43, 32, c), ink || (m ? near(m[0]) : near(a.colors?.[0])));
}
const NS = 'http://www.w3.org/2000/svg';
const img = (src, fail) => { const i = document.createElement('img'); i.src = link(src); i.alt = ''; i.draggable = false; if (fail) i.onerror = fail; return i; };
const stencil = (at) => { const m = document.createElement('i'); m.className = 'stencil'; m.style.setProperty('--m', `url("${link(`icons/${at}`)}")`); return m; };
/** An icon of a pack in this ink, for showing what a pack looks like. */
export function ofPack(at, shape, ink) { const e = document.createElement('span'); e.setAttribute('aria-hidden', 'true'); paint(e, { id: '', ink }, false, { at, shapes: shape }); return e; }
/** An icon of a pack with nothing around it, for lists to choose from. */
export function plain(at, shape) {
  const e = document.createElement('span'); e.className = 'art bare'; e.setAttribute('aria-hidden', 'true');
  if (Array.isArray(shape)) { const s = document.createElementNS(NS, 'svg'); s.setAttribute('viewBox', '0 0 24 24'); s.innerHTML = shapes(shape); e.append(s); } else e.append(shape === 1 ? stencil(at) : img(`icons/${at}`));
  return e;
}
/** An app's icon as an element. Its size comes from --s. */
export function tile(a, off) {
  const e = document.createElement('span'); e.setAttribute('aria-hidden', 'true');
  // The server may still be looking for it in the owner's pack. Then it is drawn once more.
  const draw = () => paint(e, a, off, a.pic ? null : iconOf(a, draw)); draw();
  return e;
}
function paint(e, a, off, hit) {
  // A pack of signs in one colour is printed on plates, or stands alone.
  const one = hit ? hit.shapes : !a.pack && !a.thing && inky(), chosen = a.pack && Object.hasOwn(PACKS, a.pack) ? a.pack : prefs.pack;
  const pack = one && !a.pack ? (prefs.icons.bare ? 'lines' : 'plates') : chosen;
  e.replaceChildren(); e.className = `art p-${pack}${off ? ' off' : ''}`;
  if (a.pic && /^[\w-]+$/.test(a.pic)) { e.append(img(`pictures/${a.pic}`)); return; }
  if (hit && !hit.shapes) { e.append(img(`icons/${hit.at}`, () => paint(e, a, off, null))); return; }
  if (hit) {
    const s = document.createElementNS(NS, 'svg'), cut = hit.shapes === 1, inner = cut ? '' : shapes(hit.shapes); s.setAttribute('viewBox', '0 0 64 64');
    const ink = pair(a.ink) || pair(HOUSE[kin(a)]) || near(a.colors?.[0] || (a.link && INKS.sea[0]));
    s.innerHTML = pack === 'lines' ? alone(inner) : plate(onPlate(inner), ink); e.append(s);
    // A picture that is only an outline works like a stencil.
    if (cut) { const m = stencil(hit.at); if (pack !== 'lines') m.style.color = onto(ink[0]); e.append(m); }
    return;
  }
  const back = !one && !a.pack && !a.thing && !a.sign && dress();
  if (back) { const id = short(a.id), n = [...id].reduce((t, c) => t + c.charCodeAt(0), 0); e.classList.add('dressed'); e.style.setProperty('--in', String(back.scale || .7)); e.append(img(`icons/${prefs.icons.set}/${back.back[n % back.back.length]}`)); }
  // A website without an icon in the pack keeps its own mark, on a plate like the rest.
  drawn1(e, a, one && a.link && !drawn(short(a.id)) && pack === 'plates' ? 'objects' : pack);
  if (back?.upon != null) e.append(img(`icons/${prefs.icons.set}/${back.upon}`));
}
function drawn1(e, a, pack) {
  const s = document.createElementNS(NS, 'svg'), id = kin(a);
  s.setAttribute('viewBox', '0 0 64 64');
  // Apps from the store keep their box; its colour follows the app's own.
  const c = pair(a.ink) || (pack !== 'plates' && !a.thing && !drawn(id) && !a.link && a.colors && !AS[a.icon] ? near(a.colors[0]) : a.docker && !drawn(id) ? near(a.colors?.[0]) : null);
  if (c) { s.style.setProperty('--a', c[0]); s.style.setProperty('--b', c[1]); }
  const dots = pack === 'pixels', draw = () => { s.innerHTML = markup(a, dots ? 'objects' : pack); }; draw(); // drawings from this program; names are escaped above
  e.append(s);
  if (asked && !lib.BRANDS) late.push(() => { draw(); if (dots) pixels(e, s); }); else if (dots) pixels(e, s);
}
/** A drawn thing by name, such as thing('folder'), for lists, empty pages and widgets. */
export function thing(name, o = {}) {
  const e = document.createElement('span'); e.className = `art ${o.class || ''}`; e.setAttribute('aria-hidden', 'true'); if (o.size) e.style.setProperty('--s', o.size);
  if (o.ink) drawThing(e, name, pair(o.ink)); else { e.dataset.t = name; drawThing(e, name); }
  return e;
}
/** Files and folders may come from the owner's pack too. */
function drawThing(e, name, ink) {
  const own = () => {
    const s = document.createElementNS(NS, 'svg'); s.setAttribute('viewBox', '0 0 64 64');
    if (ink) { s.style.setProperty('--a', ink[0]); s.style.setProperty('--b', ink[1]); }
    s.innerHTML = drawn(name) || drawn(AS[name]) || drawn('file') || drawn('box') || ''; e.replaceChildren(s); if (prefs.pack === 'pixels') pixels(e, s);
  };
  const f = !ink && fileOf(name); if (f) e.replaceChildren(img(`icons/${f}`, own)); else own();
}
drawWith(glyph, drawThing);
