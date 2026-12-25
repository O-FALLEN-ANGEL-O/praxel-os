// Icon packs and single icons of your own, dropped on the desktop or chosen in Settings. The server reads the file and
// says which icon belongs to what, and everything that has one changes at once.
import { h, fill, tile, icon, api, btn, ib, seg, dialog, confirm, toast, oops, sendFile, q, bytes, lift } from './core.js';
import { fit as pageFit } from './pages.js';
import { prefs, save } from './prefs.js';
import { PACKS, PLATES, ofPack, plain } from './art.js';
import { again, settle, count, has, inky, wantOf } from './kit.js';
import { guest } from './me.js';
import { line, flip, sendPicture, editLook } from './look.js';

let desk = { apps: () => [], launch() {} }, sets = [], most = 400 * 2 ** 20;
/** The desktop says what can have an icon, and opens apps. */
export const forDesk = (d) => { desk = d; };
const LAUNCHER = { id: 'launcher', name: 'All apps', icon: 'layout-grid' };
export const launcher = () => tile({ ...LAUNCHER, ...prefs.look.launcher });
const all = () => [...desk.apps(), { ...LAUNCHER, ...prefs.look.launcher }];
const inUse = () => sets.find((s) => s.id === prefs.icons.set);
const changed = () => document.dispatchEvent(new Event('packs'));
async function loadSets() { const r = await api('icons'); sets = r.sets; most = r.most; changed(); return sets; }

// ---- Changing everything, and taking it back ----
const KEEP = ['icons', 'look'], copy = () => structuredClone(Object.fromEntries(KEEP.map((k) => [k, prefs[k]])));
const back = (was) => () => { Object.assign(prefs, structuredClone(was)); save(); changed(); };
/** Puts a pack on. Resolves when the server has said what fits. */
async function wear(set, style = set.styles[0]?.[0] || '') {
  Object.assign(prefs.icons, { set: set.id, style, ...(prefs.icons.set !== set.id && { bare: prefs.pack === 'lines' }) }); save();
  await settle(all()); changed();
}
/** Gives single icons to these apps. */
function put(pairs) {
  const was = copy();
  for (const [a, own] of pairs) { const name = prefs.look[a.id]?.name; prefs.look[a.id] = { ...(name && { name }), own }; }
  save(); toast(pairs.length === 1 ? `${pairs[0][0].name} has a new icon` : `${pairs.length} icons changed`, { action: 'Undo', run: back(was) });
}

// ---- Reading what was dropped ----
const ends = (l) => new RegExp(`\\.(${l})$`, 'i');
const PICTURE = ends('svg|png|jpe?g|webp|avif|gif|ico|bmp'), USEFUL = ends('svg|png|jpe?g|webp|xml|theme'), PACK = ends('apks?|apkm|xapk|zip|tar|t?gz'), OTHER = ends('mp4|mkv|mov|avi|webm|mp3|flac|wav|ogg|pdf|docx?|xlsx?|pptx?|txt|md|csv|json|iso|img|exe|msi|dmg|deb');
const last = (p) => p.split('/').pop();
/** Every file in what was dropped, folders included. */
async function walk(entries) {
  const out = [];
  const go = async (e, at) => {
    if (out.length > 60000) throw new Error('That folder holds more than 60,000 files. Choose the folder with the icons inside it');
    if (e.isFile) { if (!at || USEFUL.test(e.name) || PACK.test(e.name)) out.push({ path: at + e.name, file: await new Promise((ok, no) => { e.file(ok, no); }) }); return; }
    if (/^(\.|node_modules$)/.test(e.name)) return;
    const r = e.createReader();
    for (;;) { const l = await new Promise((ok, no) => { r.readEntries(ok, no); }); if (!l.length) return; for (const x of l) await go(x, `${at}${e.name}/`); }
  };
  for (const e of entries) await go(e, '');
  return out;
}
/** Many files as one, the way tar does it. The browser reads each while it sends, so a large folder needs no memory. */
function bundle(files) {
  const text = new TextEncoder(), parts = [];
  const head = (name, size, kind) => {
    const b = new Uint8Array(512), put1 = (at, s) => b.set(text.encode(s), at), oct = (n, w) => n.toString(8).padStart(w, '0');
    b.set(name.subarray(0, 100)); put1(100, '0000644\0'); put1(108, '0000000\0'); put1(116, '0000000\0'); put1(124, `${oct(size, 11)} `); put1(136, `${oct(0, 11)} `); put1(148, '        '); put1(156, kind); put1(257, 'ustar\x0000');
    put1(148, `${oct(b.reduce((t, v) => t + v, 0), 6)}\0 `); return b;
  };
  const full = (n) => new Uint8Array((512 - (n % 512)) % 512);
  for (const { path, file } of files) {
    const name = text.encode(path);
    if (name.length > 100) parts.push(head(text.encode('long'), name.length, 'L'), name, full(name.length));
    parts.push(head(name, file.size, '0'), file, full(file.size));
  }
  return new Blob([...parts, new Uint8Array(1024)]);
}
/** A ticket at the bottom that says how far a long task is. A quick one never shows it. */
function ticket(say) {
  const bar = h('progress', { 'aria-label': say }), t = h('span', { class: 'cut' }, say), e = h('div', { class: 'toast going' }, t, bar), wait = setTimeout(() => lift().append(e), 350);
  return { at(v, text) { if (v == null) bar.removeAttribute('value'); else bar.value = v; if (text && t.textContent !== text) t.textContent = text; }, end() { clearTimeout(wait); e.remove(); } };
}
async function send(name, blob, own) {
  if (blob.size > most) throw new Error(`That file has ${bytes(blob.size)}. An icon pack may have ${bytes(most)}`);
  const t = ticket(`Sending ${name}`);
  try {
    const r = await sendFile(`icons?${q({ name, own: own ? 1 : null })}`, blob, (a, b) => t.at(a < b ? a / b : null, a < b ? null : 'Finding the right icon for everything'));
    await loadSets(); return r;
  } catch (e) {
    if (e.status === 413) throw new Error(`That file has ${bytes(blob.size)}, which is more than the way to your server lets through. Cloudflare stops at 100 MB. Use a smaller pack, or open PraxelOS without Cloudflare once`);
    throw e;
  } finally { t.end(); }
}

// ---- A whole pack ----
async function addPack(name, blob) {
  const was = copy(), before = sets.length ? sets : await loadSets(), r = await send(name, blob);
  if (r.set.own) return one(r, name); // an app's own icon, or a pack of one
  // The same pack again only takes room.
  const twin = before.find((s) => !s.own && s.name === r.set.name && s.count === r.set.count && s.size === r.set.size), set = twin || r.set;
  if (twin) { await api(`icons/${r.set.id}`, { method: 'DELETE' }); await loadSets(); }
  await wear(set);
  const l = all(), n = count(l);
  if (!n) { back(was)(); return toast(`${set.name} has none of the icons this desktop needs. You can still choose from it for a single one`, { bad: true }); }
  toast(`${set.name}: ${n} of ${l.length} icons changed`, { action: 'Undo', run: back(was), more: [['See them all', packDialog]] });
}

// ---- Single icons ----
/** Finds the apps that icons with these numbers are named after. */
async function named(r) {
  const l = all(), { icons } = await api(`icons/${r.set.id}`, { body: { want: l.map(wantOf) } });
  return l.map((a) => [a, icons[wantOf(a).id]]).filter(([, hit]) => hit && hit[1] && hit[0] >= r.from).map(([a, hit]) => [a, `${r.set.id}/${hit[0]}`]);
}
async function one(r, name) { const l = await named(r); if (l.length) put(l); else choose(`${r.set.id}/${r.from}`, name); }
/** Makes any picture a browser can read into one the server knows, in the size of an icon. */
async function small(file) {
  if (ends('svg|xml').test(file.name) || file.type.includes('svg')) return { blob: file };
  const img = await createImageBitmap(file).catch(() => { throw new Error('That picture could not be read. SVG, PNG, JPEG and WebP work everywhere'); });
  const { width: w, height: t } = img, s = Math.min(1, 256 / Math.max(w, t)), c = h('canvas', { width: Math.max(1, Math.round(w * s)), height: Math.max(1, Math.round(t * s)) });
  const x = c.getContext('2d'); x.imageSmoothingQuality = 'high'; x.drawImage(img, 0, 0, c.width, c.height); img.close();
  return { blob: await new Promise((ok) => { c.toBlob(ok, 'image/png'); }), photo: Math.max(w, t) >= 1000 && Math.abs(w - t) > 8 };
}
/** Sends one picture and gives back its address in the owner's own set. */
export async function sendIcon(file) { const r = await send(file.name, (await small(file)).blob, true); return `${r.set.id}/${r.from}`; }
async function addOne(file, app) {
  const { blob, photo } = await small(file);
  if (photo && !app && !await new Promise((ok) => {
    let v = null;
    dialog({ title: 'What is this picture for?', body: h('p', { class: 'muted' }, 'It can hang behind everything, or be the icon of one app.'), onclose: () => { if (v !== null) ok(v); }, actions: [
      { label: 'An icon', run: (d) => { v = true; d.close(); } }, { label: 'The wallpaper', main: true, run: async () => { const w = prefs.wallpaper; Object.assign(w, { list: [...(w.list || []), await sendPicture(file)], kind: 'pictures' }); save(); v = false; } }] });
  })) return;
  const r = await send(file.name, blob, true);
  if (app) put([[app, `${r.set.id}/${r.from}`]]); else await one(r, file.name);
}
/** Nothing has the name of this icon, so its owner says where it goes. */
function choose(own, name) {
  const d = dialog({ title: 'Which icon should it be?', body: h('div', {}, h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, `No app is called "${last(name).replace(/\.\w+$/, '')}". Choose the one it is for.`), h('div', { class: 'fitted' }, all().map((a) => h('button', { type: 'button', class: 'app', onclick: () => { d.close(); put([[a, own]]); } }, tile(a), h('span', { class: 'name' }, a.name))))) });
}

/** Takes whatever was dropped or chosen: [{ path, file }]. `app` is the icon it landed on. */
async function take(found, app) {
  const packs = found.filter((x) => PACK.test(x.path)), pics = found.filter((x) => PICTURE.test(x.path)), folder = found[0]?.path.includes('/');
  if (!found.length) throw new Error('There are no icons in that folder');
  if (found.length === 1 && !folder) {
    const { file } = found[0], text = /^(video|audio)\//.test(file.type) || OTHER.test(file.name);
    if (text) return toast(`${file.name} is not an icon or a picture. To copy it to your server, drop it on the Files window`, { bad: true, action: 'Open Files', run: () => desk.launch('files') });
    return PICTURE.test(file.name) || file.type.startsWith('image/') ? addOne(file, app) : addPack(file.name, file);
  }
  if (packs.length && packs.length >= pics.length) { for (const x of packs) await addPack(last(x.path), x.file); return; }
  const files = found.filter((x) => USEFUL.test(x.path)); if (!files.length) throw new Error('There are no icons among those files');
  const name = folder ? found[0].path.split('/')[0] : 'My icons';
  if (files.length > 24 || files.some((x) => /appfilter\.xml$/i.test(x.path))) return addPack(name, bundle(files));
  // A handful of pictures: each goes to the app with its name, and the rest of the desktop stays as it is.
  const r = await send(name, bundle(files), true), l = await named(r);
  if (l.length) put(l); else toast('Those icons are not named after an app here. You find them under Your own icons when you change an icon', { action: 'Show me', run: () => editLook(all()[0], 'pack') });
}
const busy = { on: false };
async function begin(get, app) {
  if (busy.on) return toast('One moment, the last icons are still being read');
  busy.on = true; try { await take(await get(), app); } catch (e) { oops(e); } finally { busy.on = false; }
}
/** Opens the file chooser. Any file may be chosen, because phones do not know what an icon pack is. */
export function chooseIcons() { const f = h('input', { type: 'file', multiple: true, onchange: () => begin(async () => [...f.files].map((file) => ({ path: file.name, file }))) }); f.click(); }

// ---- Dropping on the desktop ----
/** A file may be dropped anywhere. A window that wants files itself, such as Files, stops it before it gets here. */
export function catchFiles() {
  const say = h('p'), sheet = h('div', { id: 'catch', hidden: true }, h('div', { class: 'toast' }, say)); document.body.append(sheet);
  let inner = false, timer = 0, on = null;
  const mark = (b) => { if (b !== on) { on?.classList.remove('drop'); on = b; b?.classList.add('drop'); } };
  const off = () => { clearTimeout(timer); sheet.hidden = true; mark(null); };
  const ours = (e) => !inner && !e.defaultPrevented && e.dataTransfer?.types.includes('Files') && !e.target.closest?.('input[type=file]');
  // Something dragged from this page itself is not a file.
  addEventListener('dragstart', () => { inner = true; }, true); addEventListener('dragend', () => { inner = false; }, true);
  document.addEventListener('dragover', (e) => {
    if (!ours(e)) return off();
    e.preventDefault(); e.dataTransfer.dropEffect = 'copy';
    const l = [...e.dataTransfer.items || []], pic = l.length === 1 && l[0].type.startsWith('image/'), b = pic ? e.target.closest?.('.app[data-id],#dock [data-app]') : null; mark(b);
    const text = b ? `Only change ${b.querySelector('.name,.label')?.textContent || 'this icon'}` : pic ? 'Drop it on an icon to change that one, or here to find its app' : 'Drop it here to use these icons everywhere';
    if (say.textContent !== text) say.textContent = text;
    sheet.hidden = false; clearTimeout(timer); timer = setTimeout(off, 700); // no event says that the pointer left the page
  });
  document.addEventListener('drop', (e) => {
    const b = on; off(); if (!ours(e)) return; e.preventDefault();
    const id = b && (b.dataset.id || b.dataset.app), app = id && all().find((a) => a.id === id), files = [...e.dataTransfer.files];
    const entries = [...e.dataTransfer.items || []].map((i) => i.webkitGetAsEntry?.()).filter(Boolean); // only readable during the event
    begin(() => (entries.some((x) => x.isDirectory) ? walk(entries) : Promise.resolve(files.map((file) => ({ path: file.name, file })))), app);
  });
}

// ---- Choosing from a pack ----
const STYLE = { '': 'Plain', round: 'Rounded', 'round-filled': 'Rounded, filled', 'sharp-filled': 'Sharp, filled', 'two-tone': 'Two-tone', color: 'Coloured' }, called = (s) => STYLE[s] || s[0].toUpperCase() + s.slice(1);
/** Search in the packs you added. `pick` gets the address of an icon, and whether it is a sign in one colour. */
export function browse(start, own, pick) {
  let set = sets.find((s) => s.id === own?.split('/')[0]) || inUse() || sets[0], turn = 0, now = own;
  const grid = h('div', { class: 'pick', role: 'group', 'aria-label': 'Icons' }), info = h('p', { class: 'muted small', role: 'status' });
  const text = h('input', { type: 'search', 'aria-label': 'Search for an icon', autocomplete: 'off', oninput: () => { clearTimeout(browse.t); browse.t = setTimeout(draw, 180); } });
  const draw = async () => {
    const t = ++turn; text.placeholder = `Search ${set.count.toLocaleString()} icons`;
    const ask = (words) => api(`icons/${set.id}/find?${q({ q: words, style: set.styles.length > 1 && set.id === prefs.icons.set ? prefs.icons.style : '', n: 120 })}`);
    try {
      let r = await ask(text.value.trim()); if (!r.total && start && text.value === start) { text.value = ''; r = await ask(''); } if (t !== turn) return;
      fill(grid, r.icons.map(([n, name, style]) => { const at = `${set.id}/${n}`; return h('button', { type: 'button', title: name, 'aria-label': `${name}${style ? `, ${called(style)}` : ''}`, 'aria-pressed': String(at === now), onclick: (e) => { now = at; grid.querySelectorAll('[aria-pressed=true]').forEach((b) => b.setAttribute('aria-pressed', 'false')); e.currentTarget.setAttribute('aria-pressed', 'true'); pick(at, !!r.shapes[n]); } }, plain(at, r.shapes[n])); }));
      info.textContent = r.total > r.icons.length ? `The first ${r.icons.length} of ${r.total.toLocaleString()}. More letters find the rest.` : r.total ? `${r.total} found` : 'No icon has that name';
    } catch (e) { oops(e); }
  };
  text.value = start || ''; draw(); pageFit(grid);
  return h('div', {}, h('div', { class: 'pair', style: { 'margin-bottom': '8px' } }, h('select', { 'aria-label': 'Icon pack', onchange: (e) => { set = sets.find((s) => s.id === e.target.value); draw(); } }, sets.map((s) => h('option', { value: s.id, selected: s === set }, s.name))), text), grid, info);
}
export const havePacks = () => sets.length > 0;

/** Every icon of the desktop at once, those the pack does not have first. */
export function packDialog() {
  const set = inUse(); if (!set) return;
  const was = copy(), box = h('div', { class: 'stack' });
  const one1 = (a) => h('button', { type: 'button', class: 'app', onclick: () => editLook(a, 'pack') }, tile(a), h('span', { class: 'name' }, a.name));
  const draw = () => {
    const l = all(), inside = l.filter((a) => a.own || count([a])), rest = l.filter((a) => !inside.includes(a));
    fill(box, options(set), rest.length > 0 && [h('h3', {}, `${rest.length} not in this pack`), h('div', { class: 'fitted' }, rest.map(one1))], h('h3', {}, `${inside.length} changed`), h('div', { class: 'fitted' }, inside.map(one1)));
  };
  const on = () => (box.isConnected ? draw() : undefined); draw();
  for (const n of ['packs', 'prefs']) document.addEventListener(n, on);
  dialog({ title: set.name, body: box, wide: true, cancel: false, onclose: () => { for (const n of ['packs', 'prefs']) document.removeEventListener(n, on); }, actions: [{ label: 'Undo all of it', run: (d) => { back(was)(); d.close(); } }, { label: 'Done', main: true, run() {} }] });
}
/** What can be set for the pack in use. */
function options(set) {
  const i = prefs.icons, known = has(), put1 = (k) => (v) => { i[k] = v; };
  return h('div', {}, set.styles.length > 1 && line('Style', null, h('select', { style: { width: '170px' }, onchange: (e) => wear(set, e.target.value) }, set.styles.map(([s, n]) => h('option', { value: s, selected: s === i.style }, `${called(s)} (${n.toLocaleString()})`)))),
    inky() && line('Print them', null, seg([[false, 'On plates'], [true, 'Without a plate']], !!i.bare, (v) => { i.bare = v; save(); changed(); }, 'Print them')),
    known.signs && line('Small signs too', 'In menus, buttons and lists', flip(i.signs, put1('signs'))), known.files && line('Files and folders too', null, flip(i.files, put1('files'))));
}

// ---- The card in Settings ----
export function iconsCard() {
  const box = h('div'), INK = ['marigold', 'ink', 'brick', 'pine'];
  const cell = (on, run, samples, name, about) => h('button', { type: 'button', 'aria-pressed': String(on), onclick: run }, h('span', { class: 'row4' }, samples), h('b', {}, name), h('span', { class: 'muted small' }, about));
  const forget = (s) => confirm(`Remove ${s.name}?`, 'Icons that come from it return to the PraxelOS drawings. You can add it again from its file.', 'Remove', async () => {
    await api(`icons/${s.id}`, { method: 'DELETE' }); if (prefs.icons.set === s.id) prefs.icons.set = '';
    for (const [k, v] of Object.entries(prefs.look)) if (v.own?.startsWith(`${s.id}/`)) { delete v.own; if (!Object.keys(v).length) delete prefs.look[k]; }
    again(); save(); await loadSets();
  });
  let drawn = '';
  const draw = () => {
    const use = inUse(), l = use ? all() : [], loose = sets.find((s) => s.own);
    const now = h('div', {}, h('div', { class: 'packs' },
      !guest() && h('button', { type: 'button', class: 'addpack', onclick: chooseIcons }, h('span', { class: 'row4' }, icon('upload'), h('span', {}, 'Drop or choose a file')), h('b', {}, 'Add an icon pack'), h('span', { class: 'muted small' }, 'Android packs, Material icons, Linux themes, or any zip, folder or picture')),
      sets.filter((s) => !s.own).map((s) => h('div', { class: 'own' }, cell(s === use, () => wear(s).catch(oops), s.show.map(([n, v], i) => ofPack(`${s.id}/${n}`, v, INK[i])), s.name, `${s.count.toLocaleString()} icons`), !guest() && ib('x', `Remove ${s.name}`, () => forget(s)))),
      Object.entries(PACKS).map(([k, [n, about]]) => cell(!use && prefs.pack === k, () => { prefs.icons.set = ''; prefs.pack = k; save(); changed(); }, ['files', 'terminal', 'store', 'backups'].map((id, i) => tile({ id, pack: k, sample: true, icon: ['folder', 'terminal', 'store', 'archive'][i], ink: k === 'plates' ? INK[i] : null })), n, about))),
    use && h('div', { class: 'under1' }, h('div', { class: 'line' }, h('div', { class: 'grow' }, `${count(l)} of ${l.length} icons come from ${use.name}`), btn('See them all', packDialog)), options(use)),
    (use ? inky() && !prefs.icons.bare : prefs.pack === 'plates') && line('Shape of the plates', null, h('select', { style: { width: '150px' }, 'aria-label': 'Shape of the plates', onchange: (e) => { prefs.plate = e.target.value; save(); changed(); } }, PLATES.map((k) => h('option', { value: k, selected: prefs.plate === k }, k[0].toUpperCase() + k.slice(1))))),
    loose && !guest() && h('div', { class: 'line' }, h('div', { class: 'grow' }, loose.name, h('p', {}, `${loose.count} single ${loose.count === 1 ? 'icon' : 'icons'} you dropped or chose`)), btn('Remove', () => forget(loose), { kind: 'plain' })));
    const seen = now.innerHTML.replace(/(id="|url\(#)g\d+/g, '$1'); // gradients are numbered as they are drawn
    if (seen === drawn) return; // the same packs again: nothing to do for the pages around it
    drawn = seen; fill(box, ...now.childNodes);
  };
  const on = () => { if (box.isConnected) draw(); else document.removeEventListener('packs', on); };
  draw(); setTimeout(() => { document.addEventListener('packs', on); loadSets().catch(() => {}); if (prefs.icons.set) settle(all()).then(on); });
  return box;
}
export { loadSets };
