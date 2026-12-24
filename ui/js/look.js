// Everything that changes how things look: icons, wallpaper, paint, and the Settings pages for them.
import { h, fill, icon, tile, thing, api, btn, ib, seg, field, dialog, confirm, toast, oops, load, color, link } from './core.js';
import { fit as pageFit } from './pages.js';
import { prefs, save, setPrefs, resetPrefs, setStyle, setOS, themes, PAINTS, ACCENTS, COLOURS, STYLES } from './prefs.js';
import { OS, osOf, MENUS, CTLS } from './themes.js';
import { INKS, OBJECTS, THINGS, onto } from './art.js';
import { ICONS } from './icons.js';
import { iconsCard, browse, havePacks, loadSets, sendIcon } from './packs.js';
import { scenes, sceneUrl, hourOf } from './wall.js';
import { zoom } from './zoom.js';

// ---- Small controls ----
export const line = (t, sub, ctl) => h('label', { class: 'line' }, h('div', { class: 'grow' }, t, sub && h('p', {}, sub)), ctl);
/** The size you choose, and what a small screen makes of it. */
function sizeLine() {
  const how = h('span', {}), tell = () => { how.textContent = zoom() < prefs.textSize / 100 - .005 ? `This screen has room for ${Math.round(zoom() * 100)}%` : 'Makes everything larger or smaller'; }; tell();
  return line('Text and controls', how, h('select', { style: { width: '110px' }, onchange: (e) => { prefs.textSize = +e.target.value; save(); tell(); } }, [90, 100, 110, 125, 140].map((v) => h('option', { value: String(v), selected: v === prefs.textSize }, `${v}%`))));
}
export const flip = (get, set) => h('input', { type: 'checkbox', checked: !!get, onchange: (e) => { set(e.target.checked); save(); } });
export const range = (min, max, v, set, step = 1) => h('input', { type: 'range', min, max, step, value: String(v), style: { width: '45%' }, oninput: (e) => { set(+e.target.value); save(false); }, onchange: () => save() });
export const card = (t, ...k) => h('section', { class: 'card' }, h('h2', { style: { 'margin-bottom': '8px' } }, t), k);
/** Tins of paint. Any other colour is one more click. */
export function swatches(list, value, pick, any = true) {
  const box = h('div', { class: 'sw', role: 'group' });
  const draw = (v) => fill(box, list.map(([n, c]) => h('button', { type: 'button', title: n, 'aria-label': n, 'aria-pressed': String(String(v).toLowerCase() === c.toLowerCase()), style: { '--c': c, '--on-c': onto(c) }, onclick: () => { draw(c); pick(c); } })),
    any && h('input', { type: 'color', title: 'Any other colour', 'aria-label': 'Any other colour', value: color(v), onchange: (e) => { draw(e.target.value); pick(e.target.value); } }));
  draw(value); return box;
}
/** Sends a picture from this device to your server, made small enough for a screen. */
export async function sendPicture(file, most = 2880) {
  const img = await createImageBitmap(file).catch(() => { throw new Error('That picture could not be read. Use a JPEG, PNG or WebP file'); });
  const s = Math.min(1, most / Math.max(img.width, img.height)), c = h('canvas', { width: Math.max(1, Math.round(img.width * s)), height: Math.max(1, Math.round(img.height * s)) });
  c.getContext('2d').drawImage(img, 0, 0, c.width, c.height);
  // A PNG stays one while it is small, so logos keep their see-through parts.
  const blob = await new Promise((r) => c.toBlob(r, file.type === 'image/png' && most < 1000 ? 'image/png' : 'image/jpeg', .87));
  return (await api('pictures', { method: 'POST', raw: blob })).id;
}
export const pickPicture = (run, many, accept = 'image/jpeg,image/png,image/webp') => { const f = h('input', { type: 'file', accept, multiple: !!many, onchange: () => { if (f.files.length) run([...f.files]); } }); f.click(); };

// ---- Icons ----
const KEYS = ['pack', 'icon', 'colors', 'ink', 'thing', 'sign', 'pic', 'own'];
/** Only what was chosen, for prefs.look. */
export const lookOf = (v) => Object.fromEntries(KEYS.filter((k) => v[k] != null && v[k] !== '').map((k) => [k, v[k]]));
/** Edits `v` in place: a drawn thing, a sign on a plate, letters or an emoji, one of your packs, or your own picture. */
export function iconPicker(v, start) {
  const prev = h('div', { style: { '--s': '76px', flex: 'none' } }), body = h('div', { style: { 'min-height': 'min(190px,calc(100dvh/var(--z) - 215px))' } }), ink = h('div');
  const mode = () => (v.own && havePacks() ? 'pack' : v.pic || v.own ? 'pic' : v.sign ? 'sign' : v.pack === 'plates' ? 'plate' : v.thing ? 'thing' : '');
  const show = () => { fill(prev, tile(v)); body.querySelectorAll('[data-k]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.k === (at === 'thing' ? v.thing : v.icon)))); };
  const clean = () => { for (const k of ['thing', 'sign', 'pic', 'pack', 'own']) delete v[k]; };
  const grid = (names, one, pick) => { const g = h('div', { class: 'pick', role: 'group' }, names.map((k) => h('button', { type: 'button', title: k.replace(/-/g, ' '), 'aria-label': k.replace(/-/g, ' '), 'data-k': k, onclick: () => { pick(k); show(); } }, one(k)))); pageFit(g); return g; };
  let at = start || mode(), dull = false; // a coloured icon of a pack takes no ink
  const tabs = h('div', { class: 'wrapseg' }), seg1 = () => fill(tabs, seg([['', 'Default'], ['thing', 'Drawn'], ['plate', 'Sign'], ['sign', 'Letters'], havePacks() && ['pack', 'Pack'], ['pic', 'Picture']].filter(Boolean), at, (k) => { at = k; dull = false; if (!k) clean(); draw(); }, 'Kind of icon'));
  const draw = () => {
    const inks = at !== 'pic' && h('div', { role: 'group', 'aria-label': 'Ink' }, swatches(Object.entries(INKS).map(([n, [c]]) => [n, c]), v.ink || '', (c) => { v.ink = c; show(); }));
    fill(ink, !dull && inks);
    fill(body, at === 'pack' ? browse(v.name, v.own, (own, plain) => { clean(); v.own = own; dull = !plain; fill(ink, !dull && inks); show(); }) : at === '' ? h('p', { class: 'muted' }, 'The icon that comes with it, in the style you chose for all icons.')
      : at === 'thing' ? grid([...Object.keys(OBJECTS), ...Object.keys(THINGS)], (k) => thing(k), (k) => { clean(); v.thing = k; })
        : at === 'plate' ? grid(Object.keys(ICONS), (k) => icon(k), (k) => { clean(); v.pack = 'plates'; v.icon = k; })
          : at === 'sign' ? field('One to three letters, or an emoji', h('input', { value: v.sign || '', maxlength: 8, autocomplete: 'off', oninput: (e) => { clean(); v.sign = [...new Intl.Segmenter().segment(e.target.value.trim())].slice(0, 3).map((x) => x.segment).join(''); show(); } }))
            : h('div', { class: 'stack', style: { 'justify-items': 'start' } }, h('p', { class: 'muted' }, 'A square picture works best, and an SVG stays sharp at any size. It is kept on your server and only you can see it.'), btn('Choose a picture', () => pickPicture(([f]) => sendIcon(f).then((own) => { clean(); v.own = own; show(); }, oops), false, 'image/*,.svg,.ico'), { icon: 'upload' })));
    show();
  };
  // The list of packs may still be on its way.
  if (start !== 'pack' || havePacks()) draw(); seg1();
  if (!havePacks()) loadSets().then(() => { if (havePacks()) { if (!start) at = mode(); seg1(); draw(); } }, () => {});
  return h('div', { class: 'stack', style: { 'margin-bottom': '12px' } }, tabs, body, h('div', { style: { display: 'flex', gap: '18px', 'align-items': 'center' } }, prev, ink));
}
export function editLook(a, mode) {
  const { name: was } = a, own = prefs.look[a.id] || {}, v = { ...a, ...own }, name = h('input', { value: was, maxlength: 40, required: true });
  dialog({ title: 'Name and icon', body: [field('Name', name), iconPicker(v, mode)], actions: [
    own && Object.keys(own).length > 0 && { label: 'As it was', run: (d) => { delete prefs.look[a.id]; save(); d.close(); } },
    { label: 'Save', main: true, run: () => { prefs.look[a.id] = { name: name.value.trim(), ...lookOf(v) }; save(); } }].filter(Boolean) });
}
export function editLink(l) {
  const v = { id: l?.id, name: l?.name, url: l?.url, icon: l?.icon || 'globe', colors: l?.colors, link: {}, ...l, ...(l && prefs.look[l.id]) };
  const name = h('input', { value: l?.name || '', required: true, maxlength: 40 }), url = h('input', { type: 'url', value: l?.url || '', placeholder: 'https://', required: true, pattern: 'https?://.+' });
  const pick = h('div'), redo = () => { v.name = name.value.trim(); v.url = url.value.trim(); fill(pick, iconPicker(v)); };
  name.onchange = redo; url.onchange = redo; redo();
  dialog({ title: l ? 'Edit website' : 'Add a website', body: [field('Name', name), field('Web address', url), pick], actions: [{ label: 'Save', main: true, run: () => {
    const n = { id: l?.id || `link-${Date.now().toString(36)}`, name: name.value.trim(), url: url.value.trim(), ...lookOf(v) };
    if (!/^https?:\/\//.test(n.url)) throw new Error('Start the address with https://');
    if (l) { prefs.links = prefs.links.map((x) => (x.id === l.id ? n : x)); delete prefs.look[l.id]; } else prefs.links.push(n);
    save(); document.dispatchEvent(new Event('links'));
  } }] });
}

// ---- Wallpaper ----
export function redrawScene() { prefs.wallpaper.seed = 1 + Math.floor(Math.random() * 9998); save(); }
const HOURS = [['auto', 'Follows the clock'], ['theme', 'Follows light and dark'], ['dawn', 'Dawn'], ['day', 'Day'], ['dusk', 'Dusk'], ['night', 'Night']];
function wallpaper(redo) {
  const w = prefs.wallpaper, box = h('div', { class: 'walls' }), pics = h('div', { class: 'walls' }), set = (v) => { Object.assign(w, v); save(); redo(); };
  const hour = hourOf(w);
  scenes().then((l) => fill(box, l.map((s) => h('button', { type: 'button', 'aria-pressed': String(w.kind === 'scene' && w.id === s.id), onclick: () => set({ kind: 'scene', id: s.id }) }, h('img', { src: sceneUrl(s.id, hour, w.kind === 'scene' && w.id === s.id ? w.seed : 4, 320, 200), alt: '', loading: 'lazy' }), h('span', {}, s.name)))), oops);
  const drawPics = () => api('pictures').then((l) => {
    const mine = l.filter((p) => w.list.includes(p.id));
    fill(pics, mine.map((p) => h('div', { class: 'own' }, h('button', { type: 'button', 'aria-label': 'Use this picture', 'aria-pressed': String(w.kind === 'pictures'), onclick: () => set({ kind: 'pictures' }) }, h('img', { src: link(`pictures/${p.id}`), alt: '', loading: 'lazy' })), ib('x', 'Remove this picture', () => { const list = w.list.filter((x) => x !== p.id); api(`pictures/${p.id}`, { method: 'DELETE' }).catch(oops); set({ list, ...(!list.length && w.kind === 'pictures' && { kind: 'scene' }) }); }))));
  }, () => {});
  if (w.list?.length) drawPics();
  const adding = btn('Add your own pictures', () => pickPicture(async (files) => { adding.disabled = true; try { for (const f of files.slice(0, 20)) w.list = [...(w.list || []), await sendPicture(f)]; set({ kind: 'pictures' }); } catch (e) { oops(e); save(); redo(); } }, true), { icon: 'upload' });
  return card('Wallpaper', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'Your server draws these in Rust, at the exact size of each screen and in the light of the hour.'), box, w.list?.length > 0 && [h('h3', { style: { margin: '14px 0 8px' } }, 'Your pictures'), pics],
    h('div', { style: { display: 'flex', gap: '8px', 'flex-wrap': 'wrap', margin: '12px 0 4px' } }, w.kind === 'scene' && btn('Draw another view', () => { redrawScene(); redo(); }, { icon: 'refresh-cw' }), adding, btn('One plain colour', () => set({ kind: 'plain', ink: prefs.paint }), { icon: 'square' })),
    w.kind === 'scene' && h('label', { class: 'line' }, h('span', { class: 'grow' }, 'Light'), h('select', { style: { width: '190px' }, onchange: (e) => set({ hour: e.target.value }) }, HOURS.map(([k, n]) => h('option', { value: k, selected: w.hour === k }, n)))),
    w.kind === 'pictures' && w.list?.length > 1 && line('Next picture', null, seg([['hour', 'Every hour'], ['day', 'Every day'], ['never', 'Never']], w.every, (v) => { w.every = v; save(); }, 'Next picture')),
    w.kind === 'plain' && h('div', { class: 'line' }, h('span', { class: 'grow' }, 'Colour'), swatches(PAINTS, w.ink, (c) => { w.ink = c; save(); })),
    line('Darken it', 'Makes light text easier to read', range(0, 70, w.dim, (v) => { w.dim = v; })));
}

// ---- Settings pages ----
/** A tiny drawing of each layout, in percent: [left, top, width, height, kind]. */
const MINI = {
  home: [[7, 12, 30, 20, 't'], [7, 38, 24, 3], [8, 52, 7, 12, 'a'], [18, 52, 7, 12, 'a'], [28, 52, 7, 12, 'a'], [6, 65, 32, 3, 'p'], [56, 12, 18, 20, 'w'], [77, 12, 18, 20, 'w'], [56, 37, 39, 20, 'w'], [28, 90, 44, 5, 'p']],
  desktop: [[4, 12, 7, 12, 'a'], [4, 32, 7, 12, 'a'], [4, 52, 7, 12, 'a'], [15, 12, 7, 12, 'a'], [62, 14, 32, 22, 'w'], [48, 50, 20, 22, 'w'], [28, 90, 44, 5, 'p']],
  taskbar: [[4, 8, 7, 12, 'a'], [4, 28, 7, 12, 'a'], [4, 48, 7, 12, 'a'], [66, 10, 28, 26, 'w'], [66, 42, 28, 20, 'w'], [0, 86, 100, 14, 'p']],
  board: [[4, 14, 5, 60, 'p'], [16, 10, 80, 7], [16, 24, 24, 26, 'w'], [44, 24, 24, 26, 'w'], [72, 24, 24, 56, 'w'], [16, 56, 52, 24, 'w']],
};
/** A small picture of each look: its own wallpaper, bar, dock and window, in its own colours. */
function screen(id, o) {
  const { wallpaper: w, dock, style, tasks, ctl, buttons } = o.set, day = prefs.theme === 'paper' || (prefs.theme === 'auto' && (o.classic || matchMedia('(prefers-color-scheme:light)').matches));
  const back = w.kind === 'plain' ? h('i', { class: 'p', style: { background: w.ink } }) : h('img', { src: sceneUrl(w.id, hourOf(w, day), w.seed, 320, 200), alt: '', loading: 'lazy' });
  return h('span', { class: `os1 s-${style} d-${dock.pos} t-${tasks} b-${buttons} ${id === 'praxel' ? 'own' : ''}`, style: id === 'praxel' ? { '--own': (prefs.os ? prefs.looks.praxel?.paint : prefs.paint) || '#2C5648' } : null, 'data-theme': day ? 'paper' : 'slate', 'data-os': id === 'praxel' ? null : id, 'data-ctl': ctl, 'aria-hidden': 'true' }, back, h('i', { class: 'w' }, h('i', { class: 't' }, h('i'), h('i'), h('i'))), h('i', { class: 'b' }), h('i', { class: 'd' }, [0, 1, 2, 3, 4].map(() => h('i'))));
}
/** Changes the look of everything at once, softly where the browser can, with a way back. */
export function wearOS(id, done) {
  const again = (prefs.os || 'praxel') === id, name = OS[id].name; let back;
  const swap = (run) => {
    const all = () => { run(); done?.(); document.dispatchEvent(new Event('pages')); document.querySelector(`:is(.win.active,dialog) .oses [data-look="${prefs.os || 'praxel'}"]`)?.focus({ preventScroll: true }); };
    if (document.startViewTransition && prefs.motion && !document.hidden && !matchMedia('(prefers-reduced-motion:reduce)').matches) document.startViewTransition(all).finished.catch(() => {}); else all();
  };
  swap(() => { back = setOS(id); }); toast(again ? `${name} is as it came` : `Everything looks like ${name}`, { action: 'Undo', run: () => swap(back) });
}
/** done runs after a look was chosen. few: small ones, for the panel in the bar. */
export const osCards = (done, few, first) => h('div', { class: `oses ${few ? 'few' : ''}`, role: 'group', 'aria-label': 'The look of the whole system' }, Object.entries(OS).map(([id, o]) => h('button', { type: 'button', 'data-look': id, title: few ? o.about : null, autofocus: first && (prefs.os || 'praxel') === id, 'aria-pressed': String((prefs.os || 'praxel') === id), onclick: () => wearOS(id, done) }, screen(id, o), h('b', {}, o.name), !few && h('span', { class: 'muted small' }, o.about))));
/** Shown once, after the server was set up. */
export function firstLook(then) {
  const body = h('div', { class: 'stack' }), draw = () => fill(body, h('p', { class: 'muted' }, 'You can change this at any time in Settings, and every part of it on its own.'), osCards(draw, true, true)); draw();
  dialog({ title: 'How should your server look?', body, wide: true, cancel: false, onclose: then, actions: [{ label: 'Done', main: true, run() {} }] });
}
const mini = (k) => h('span', { class: 'mini', 'aria-hidden': 'true' }, MINI[k].map(([l, t, w, x, c]) => h('i', { class: c || '', style: { left: `${l}%`, top: `${t}%`, width: `${w}%`, height: `${x}%` } })));
export function lookTab(redo) {
  const css = h('textarea', { class: 'mono', rows: 6, spellcheck: false, value: prefs.css, 'aria-label': 'Your own CSS', placeholder: '.now { rotate: -2deg; }' });
  const os = osOf(prefs.os), own = os?.accent[document.documentElement.dataset.theme === 'paper' ? 0 : 1], pick = (key, list, label) => h('select', { style: { width: '190px' }, 'aria-label': label, onchange: (e) => { prefs[key] = e.target.value; save(); redo(); } }, list.map(([k, n]) => h('option', { value: k, selected: prefs[key] === k }, n)));
  return [card('The whole system', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'One click changes the bars, windows, menus, icons, type, colours and wallpaper. Each look keeps what you change in it. Choose it again to have it as it came.'), osCards(redo), line('Keep my wallpaper', 'When you choose another look', flip(prefs.keepWall, (v) => { prefs.keepWall = v; }))), wallpaper(redo),
    card('Colours', h('div', { class: 'wrapseg' }, seg(themes(), prefs.theme, (v) => { prefs.theme = v; save(); redo(); }, 'Theme')),
      os ? [h('h3', { style: { margin: '16px 0 8px' } }, 'Your colour'), swatches([[`From ${os.name}`, own], ...COLOURS.filter(([, c]) => c !== own)], prefs.accent || own, (c) => { prefs.accent = c === own ? '' : c; save(); })]
        : [h('h3', { style: { margin: '16px 0 8px' } }, 'Paint on frames and the shelf'), swatches(PAINTS, prefs.paint, (c) => { prefs.paint = c; save(); }), h('h3', { style: { margin: '16px 0 8px' } }, 'Buttons and highlights'), swatches(ACCENTS, prefs.accent, (c) => { prefs.accent = c; save(); })]),
    card('Icons', iconsCard(), line('Size', null, range(44, 88, prefs.iconSize, (v) => { prefs.iconSize = v; }, 2)), h('p', { class: 'muted small', style: { 'margin-top': '8px' } }, 'To change just one icon, drop a picture on it, or right-click it. On a phone, press it for a moment.')),
    card('Layout', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'For computers and tablets. Phones always show one tidy home screen.'), h('div', { class: 'styles' }, Object.entries(STYLES).map(([k, [n, about]]) => h('button', { type: 'button', 'aria-pressed': String(prefs.style === k), onclick: () => { setStyle(k); redo(); } }, mini(k), h('b', {}, n), h('span', { class: 'muted small' }, about)))),
      line('All apps open as', null, pick('menu', MENUS, 'All apps open as')), prefs.style === 'taskbar' && line('Apps on the bar', null, pick('tasks', [['middle', 'In the middle'], ['left', 'On the left'], ['names', 'On the left, with names']], 'Apps on the bar'))),
    card('Windows and text', !os && line('Window frame', null, seg([['tab', 'Folder tab'], ['bar', 'Plain bar']], prefs.frame, (v) => { prefs.frame = v; save(); }, 'Window frame')), line('Shape of the window buttons', null, pick('ctl', CTLS, 'Shape of the window buttons')), line('Window buttons', null, seg([['left', 'Left'], ['right', 'Right']], prefs.buttons, (v) => { prefs.buttons = v; save(); }, 'Window buttons')),
      sizeLine(), line('Movement', 'Small animations when things open', flip(prefs.motion, (v) => { prefs.motion = v; })), line('24-hour clock', null, flip(prefs.clock24, (v) => { prefs.clock24 = v; }))),
    card('Your own CSS', h('p', { class: 'muted', style: { 'margin-bottom': '8px' } }, 'Change anything you can see. If it goes wrong, open this page with ?safe at the end of the address.'), css, h('div', { style: { 'margin-top': '10px' } }, btn('Apply', () => { prefs.css = css.value; save(); toast('Applied'); })))];
}
export function homeTab(redo, { catalogue, gallery }) {
  const name = h('input', { value: prefs.name, maxlength: 30, onchange: () => { prefs.name = name.value.trim() || 'PraxelOS'; save(); } }), hidden = catalogue().filter((a) => prefs.hidden.includes(a.id));
  return [card('Names', field('What this system is called', name), field('What it should call you', h('input', { value: prefs.owner, maxlength: 30, autocomplete: 'off', onchange: (e) => { prefs.owner = e.target.value.trim(); save(); } }))),
    card(prefs.style === 'taskbar' ? 'Bar' : 'Shelf', h('p', { class: 'muted' }, 'Drag icons onto it, along it or off it. On a phone, press an icon for a moment.'), prefs.style !== 'taskbar' && line('Where', 'On computers and tablets', seg([['left', 'Left'], ['bottom', 'Bottom'], ['right', 'Right']], prefs.dock.pos, (v) => { prefs.dock.pos = v; save(); }, 'Where the shelf is')), line('Size', null, range(prefs.os ? 24 : 36, 76, prefs.dock.size, (v) => { prefs.dock.size = v; }, 2)), prefs.style !== 'taskbar' && line('Hide until needed', null, flip(prefs.dock.hide, (v) => { prefs.dock.hide = v; }))),
    card('Widgets', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'Right-click a widget, or press it for a moment, to change its face, panel, size, ink and icon.'), btn('Add widgets', gallery, { icon: 'plus' })),
    card('Websites', h('p', { class: 'muted' }, 'Shortcuts on your home screen. PraxelOS also checks that they are up.'), prefs.links.map((l) => h('div', { class: 'line', style: { '--s': '34px' } }, tile({ ...l, link: l, ...prefs.look[l.id] }), h('div', { class: 'grow' }, h('div', { class: 'cut' }, l.name), h('p', { class: 'cut' }, l.url)), ib('pencil', `Edit ${l.name}`, () => editLink(l)))), h('div', { style: { 'margin-top': '10px' } }, btn('Add a website', () => editLink(), { icon: 'plus' }))),
    hidden.length > 0 && card('Hidden apps', hidden.map((a) => h('div', { class: 'line', style: { '--s': '34px' } }, tile(a), h('span', { class: 'grow' }, a.name), btn('Show', () => { prefs.hidden = prefs.hidden.filter((x) => x !== a.id); save(); redo(); })))),
    card('Settings file', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'Everything you customised, in one file you can keep or bring to another server. Your own pictures and icon packs are not in it.'), h('div', { style: { display: 'flex', gap: '8px', 'flex-wrap': 'wrap' } }, btn('Export', () => { const u = URL.createObjectURL(new Blob([JSON.stringify(prefs, null, 2)], { type: 'application/json' })); h('a', { href: u, download: 'praxelos-settings.json' }).click(); setTimeout(() => URL.revokeObjectURL(u), 1000); }, { icon: 'download' }),
      btn('Import', () => { const f = h('input', { type: 'file', accept: '.json', onchange: async () => { try { const v = JSON.parse(await f.files[0].text()), { steps } = prefs; setPrefs(v); prefs.steps = steps; save(); redo(); toast('Settings imported'); /* First steps belong to this server */ } catch { toast('That is not a PraxelOS settings file', { bad: true }); } } }); f.click(); }, { icon: 'upload' }),
      btn('Reset the look', () => confirm('Reset how everything looks?', 'Wallpaper, colours, icons, shelf and widgets return to the start. Your websites, apps, notes and files stay.', 'Reset', () => { resetPrefs(); redo(); }), { kind: 'danger' })))];
}
