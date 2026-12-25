// Settings, You: the picture, the name, the password and the lock of whoever is signed in.
import { h, fill, icon, api, btn, ib, dialog, field, toast, oops, doing } from '../core.js';
import { signOut, launch } from '../shell.js';
import { prefs, save } from '../prefs.js';
import { card, line, pickPicture } from '../look.js';
import { me, face } from '../me.js';
import { FACES } from '../art/people.js';
import { fit } from '../pages.js';

export const ROLES = { owner: 'Owner', admin: 'Administrator', guest: 'Guest' };
const MAY = { owner: 'This server is yours. You decide who else may come in.', admin: 'You can do everything here, except change the owner and other administrators.', guest: 'You see the apps that were chosen for you. The look and the settings here are your own.' };
/** The shell and the door draw it again when they hear of it. */
const changed = (m) => { Object.assign(me, m); document.dispatchEvent(new Event('me')); };
/** Puts the keyboard on something that may stand on another page of a window: turns to it first. */
export const goTo = (e) => { if (!e) return; const r = e.closest('.scroll'); if (r) fit(r).reveal(e); e.focus({ preventScroll: true }); };
export const touchOnly = () => !matchMedia('(any-pointer:fine),(any-hover:hover)').matches;

/** A field for a password, with a button that shows it. `o.auto` tells a password manager which one it is. */
export function secret(id, label, o = {}) {
  const input = h('input', { id, name: id, type: 'password', autocomplete: o.auto, required: true, minlength: o.least, autofocus: o.first, autocapitalize: 'none', spellcheck: 'false', enterkeyhint: o.enter || 'done', 'aria-describedby': o.help && `${id}-help`, oninput: () => input.setCustomValidity('') });
  const show = ib('eye', 'Show the password', () => { const on = input.type === 'password'; input.type = on ? 'text' : 'password'; show.setAttribute('aria-pressed', String(on)); fill(show, icon(on ? 'eye-off' : 'eye')); }); show.setAttribute('aria-pressed', 'false');
  return { input, el: h('div', { class: 'field' }, h('label', { for: id }, label), h('div', { class: 'with1' }, input, show), o.help && h('small', { id: `${id}-help` }, o.help)) };
}

// ---- The picture ----
/** Any photo as a square of 256 dots, small enough to send. `at` says which part: the middle, and how close. */
async function square(img, at) {
  const s = Math.min(img.width, img.height) / at.near, c = h('canvas', { width: 256, height: 256 }), x = c.getContext('2d');
  x.fillStyle = '#FBF6EA'; x.fillRect(0, 0, 256, 256); x.imageSmoothingQuality = 'high'; // what is see-through becomes paper
  x.drawImage(img, at.x * img.width - s / 2, at.y * img.height - s / 2, s, s, 0, 0, 256, 256);
  const as = (type, q) => new Promise((r) => c.toBlob(r, type, q)), b = await as('image/webp', .88);
  return b?.type === 'image/webp' ? b : as('image/jpeg', .9); // Safari only writes JPEG
}
/** Files that are dropped here come to `run`, and not to the desktop, which would take them for icons. */
function dropPhoto(el, run) {
  const has = (e) => e.dataTransfer?.types.includes('Files'), off = () => el.classList.remove('drop');
  el.addEventListener('dragover', (e) => { if (!has(e)) return; e.preventDefault(); e.dataTransfer.dropEffect = 'copy'; el.classList.add('drop'); });
  el.addEventListener('dragleave', (e) => { if (!el.contains(e.relatedTarget)) off(); });
  el.addEventListener('drop', (e) => { off(); if (!has(e)) return; e.preventDefault(); if (e.dataTransfer.files[0]) run(e.dataTransfer.files[0]); });
  return el;
}
/** Which part of the photo is shown: drag it or use the arrow keys, and the slider goes closer. */
async function photo(file, done) {
  let img; try { img = await createImageBitmap(file); } catch { toast('That picture could not be read. Use a JPEG, PNG or WebP file', { bad: true }); return; }
  const W = 240, at = { x: .5, y: img.height > img.width ? .42 : .5, near: 1 }, c = h('canvas', { width: W * 2, height: W * 2, tabindex: 0, role: 'img', 'aria-label': 'Your photo. The arrow keys move it' }), x = c.getContext('2d');
  const side = () => Math.min(img.width, img.height) / at.near;
  const draw = () => {
    const s = side(), hold = (v, n) => Math.min(1 - s / n / 2, Math.max(s / n / 2, v)); at.x = hold(at.x, img.width); at.y = hold(at.y, img.height);
    x.fillStyle = '#FBF6EA'; x.fillRect(0, 0, W * 2, W * 2); x.imageSmoothingQuality = 'high'; x.drawImage(img, at.x * img.width - s / 2, at.y * img.height - s / 2, s, s, 0, 0, W * 2, W * 2);
  };
  const by = (dx, dy) => { const s = side(); at.x -= dx * s / img.width; at.y -= dy * s / img.height; draw(); };
  let from = null; c.addEventListener('pointerdown', (e) => { from = [e.clientX, e.clientY]; c.setPointerCapture(e.pointerId); });
  c.addEventListener('pointermove', (e) => { if (!from) return; const w = c.getBoundingClientRect().width; by((e.clientX - from[0]) / w, (e.clientY - from[1]) / w); from = [e.clientX, e.clientY]; });
  for (const n of ['pointerup', 'pointercancel']) c.addEventListener(n, () => { from = null; });
  c.addEventListener('keydown', (e) => { const d = { ArrowLeft: [-.04, 0], ArrowRight: [.04, 0], ArrowUp: [0, -.04], ArrowDown: [0, .04] }[e.key]; if (d) { e.preventDefault(); by(...d); } });
  draw();
  dialog({ title: 'Your photo', body: h('div', { class: 'crop1' }, h('div', { class: 'face' }, c), h('div', {}, field('How close', h('input', { type: 'range', min: 1, max: 4, step: .02, value: '1', oninput: (e) => { at.near = +e.target.value; draw(); } })), h('p', { class: 'muted small' }, 'Drag the photo to move it. Only this part is sent to your server.'))),
    actions: [{ label: 'Use this photo', main: true, run: async () => { changed(await api('me/picture', { method: 'POST', raw: await square(img, at) })); done?.(); } }], onclose: () => img.close() });
}
/** All pictures to choose from. A press puts one on at once. */
function choose(after) {
  const big = h('div', { class: 'now2' }), said = h('p', { class: 'muted small', role: 'status' }), letter = h('button', { type: 'button', 'data-f': '', 'aria-label': 'The first letter of your name' }), all = h('div', { class: 'grid faces1', role: 'group', 'aria-label': 'Pictures' });
  const name = () => (me.face.startsWith('own') ? 'Your photo' : FACES.find(([id]) => me.face === `drawn:${id}`)?.[1] || 'The first letter of your name');
  const mark = () => { fill(big, face(me)); fill(letter, face({ name: me.name, face: '' })); said.textContent = name(); all.querySelectorAll('[data-f]').forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.f === (me.face.startsWith('own') ? 'own' : me.face)))); after(); };
  const use = async (f) => { try { changed(!f && me.face.startsWith('own') ? await api('me/picture', { method: 'DELETE' }) : await api('me', { method: 'PUT', body: { face: f } })); mark(); } catch (e) { oops(e); } };
  const own = () => pickPicture(([f]) => photo(f, mark), false, 'image/*');
  letter.onclick = () => use('');
  fill(all, FACES.map(([id, n]) => h('button', { type: 'button', 'data-f': `drawn:${id}`, title: n, 'aria-label': n, onclick: () => use(`drawn:${id}`) }, face({ face: `drawn:${id}` }))), letter);
  const d = dialog({ title: 'Your picture', wide: true, cancel: false, body: [h('div', { class: 'pick1' }, big, h('div', { class: 'grow' }, said, btn('Use your own photo', own, { icon: 'upload' }), !touchOnly() && h('p', { class: 'muted small' }, 'Or drop one here.'))), all], actions: [{ label: 'Done', main: true, run: () => {} }] });
  dropPhoto(d, (f) => photo(f, mark)); mark();
}

// ---- The password ----
/** `done` runs after the change: the other devices are gone from the list then. */
export function password(done) {
  const now = secret('current-password', 'The one you have now', { auto: 'current-password', first: true, enter: 'next' }), next = secret('new-password', 'A new one', { auto: 'new-password', least: 12, help: 'At least 12 characters. A few words in a row are easy to remember.' });
  next.input.setAttribute('passwordrules', 'minlength: 12;');
  // A password manager wants to know whose password it is.
  const who = h('input', { type: 'text', name: 'username', autocomplete: 'username', value: me.name || prefs.name, readonly: true, tabindex: -1, class: 'sr', 'aria-hidden': 'true' });
  dialog({ title: 'Change your password', body: [who, now.el, next.el, h('p', { class: 'muted small' }, 'Your other devices are signed out and ask for the new one.')], actions: [{ label: 'Change the password', main: true, run: async () => {
    if (now.input.value === next.input.value) throw new Error('That is the password you have already');
    await api('auth/password', { body: { current: now.input.value, password: next.input.value } }); toast('Your password is changed'); done?.();
  } }] });
}

// ---- The page ----
const IDLE = [[0, 'Never'], [5, 'After 5 minutes'], [15, 'After 15 minutes'], [30, 'After 30 minutes'], [60, 'After 1 hour']];
export const youTab = () => {
  const pic = h('button', { type: 'button', class: 'face1', 'aria-label': 'Change your picture', title: 'Change your picture', onclick: () => choose(draw) }), draw = () => fill(pic, face(me), h('span', { class: 'pen1' }, icon('pencil')));
  const name = h('input', { id: 'me-name', name: 'name', value: me.name, maxlength: 40, required: me.role !== 'owner', autocomplete: 'name', enterkeyhint: 'done', 'aria-describedby': 'me-may', oninput: () => { name.setCustomValidity(''); keep.disabled = name.value.trim() === me.name; } });
  const keep = h('button', { class: 'btn', type: 'submit', disabled: true }, 'Save');
  const form = h('form', { class: 'field', onsubmit: (e) => { e.preventDefault(); const here = document.activeElement === keep; doing(keep, async () => { changed(await api('me', { method: 'PUT', body: { name: name.value.trim() } })); name.value = me.name; draw(); toast(me.name ? `Your name is ${me.name} now` : 'You have no name here now'); }).then(() => { keep.disabled = name.value.trim() === me.name; if (here && keep.disabled) name.focus({ preventScroll: true }); }); } },
    h('label', { for: 'me-name' }, 'Your name'), h('div', { class: 'with1' }, name, keep));
  const row = (t, sub, ...ctl) => h('div', { class: 'line' }, h('div', { class: 'grow' }, t, h('p', {}, sub)), ctl);
  draw();
  return [
    dropPhoto(h('section', { class: 'card you1' }, pic, h('div', {}, form, h('p', { class: 'muted', id: 'me-may' }, h('b', {}, ROLES[me.role]), '. ', MAY[me.role]))), (f) => photo(f, draw)),
    card('Signing in and locking',
      row('Password', 'Changing it signs out your other devices', btn('Change', () => password())),
      row('Code and passkeys', 'A second step, a fingerprint, and the devices that are signed in', btn('Open Security', () => launch('settings', { tab: 'security' }))),
      line('Lock by itself', 'When nobody touches this page for a while', h('select', { name: 'idle', class: 'auto1', onchange: (e) => { prefs.idle = +e.target.value; save(); } }, IDLE.map(([v, l]) => h('option', { value: String(v), selected: prefs.idle === v }, l)))),
      h('div', { class: 'acts1 under1' }, btn('Lock now', () => import('../door.js').then((d) => d.lock()).catch(oops), { icon: 'lock' }), btn('Sign out', signOut, { icon: 'log-out' }), !touchOnly() && h('span', { class: 'muted small' }, 'Ctrl+Alt+L locks from anywhere'))),
  ];
};
