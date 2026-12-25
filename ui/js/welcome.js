// The first start: from a new server to a desktop of your own in five short steps, all on one sheet that hangs on the closed door.
// Whoever gets an account later has three of them. The page may be loaded again in the middle: it goes on where it was.
import { h, fill, icon, ib, btn, api, codeBox, seg } from './core.js';
import { prefs, save, load, flush, unsaved, apply } from './prefs.js';
import { format, bigTime } from './clock.js';
import { me, face, whoAmI } from './me.js';
import * as art from './art/people.js';
import { porch, entry, secret, no, clear } from './door.js';
import { stage, cover } from './stage.js';
import { still } from './motion.js';

const wait = (ms) => new Promise((f) => setTimeout(f, ms)), touch = () => matchMedia('(pointer:coarse)').matches;
/** What was filled in so far. Going back loses nothing. */
const st = { code: '', name: '', face: '', photo: null, zone: '', word: '', machine: null };

// ---- Hello ----
/** The sign of the system is printed on the door in three passes, as on a poster. Any key or click is enough to have it finished. */
function hello() {
  const P = 'M12 4h24a19.5 19.5 0 0 1 0 39h-5.500v17H12zM35 14.500a9.300 9.300 0 1 0 .01 0z', pass = (cls, inner) => { const e = h('i', { class: cls }); e.innerHTML = `<svg viewBox="-6 -4 76 76">${inner}</svg>`; return e; };
  const print = h('div', { class: 'print', 'aria-hidden': 'true' }, pass('p1', `<path class="paint" fill-rule="evenodd" d="${P}"/>`), pass('p2', `<path class="hatch" d="M53 14l6 6M56 24l6 6M53 33l6 6M44 42l6 6M34 47l6 6M34 54l6 6M14 62l5 5M22 62l5 5M30 62l5 5"/><path class="line" d="${P}"/>`), pass('p3', '<circle class="knob" cx="35" cy="23.800" r="6.200"/>'), h('i', { class: 'word' }, 'PraxelOS'), h('i', { class: 'squeegee' }));
  const go = h('button', { type: 'submit', class: 'btn primary' }, 'Start');
  return new Promise((f) => {
    const el = porch('first hello', false, h('form', { class: 'poster', onsubmit: (e) => { e.preventDefault(); done(); f(el); } }, print, h('div', { class: 'hi' }, h('h1', {}, 'This server is getting its own desktop'), h('p', {}, 'Five short steps, about two minutes. You can change everything later.'), go)));
    const finish = () => { if (el.classList.contains('printed')) return; el.classList.add('printed'); setTimeout(() => go.focus({ preventScroll: true })); }, t = setTimeout(finish, still() ? 0 : 2150), done = () => { clearTimeout(t); for (const n of ['keydown', 'pointerdown']) removeEventListener(n, finish, true); };
    for (const n of ['keydown', 'pointerdown']) addEventListener(n, finish, true); document.body.append(el); if (still()) finish();
  });
}

// ---- The sheet ----
/** One step after another. A step answers { title, lead, body, first, label, next } and may be asked again when somebody comes back to it. */
async function steps(el, list, at, of) {
  const count = h('span', { class: 'num' }), marks = h('span', { class: 'marks', 'aria-hidden': 'true' }), title = h('h1', { id: 'step-t', tabindex: -1 }), lead = h('p', { class: 'lead2' }), body = h('div', { class: 'body1' }), err = h('p', { class: 'err', role: 'alert' });
  const back = btn('Back', () => turn(-1).catch((x) => { err.textContent = x.message; })), next = h('button', { type: 'submit', class: 'btn primary' }, 'Next'); let i = at, now, busy = false, end; const over = new Promise((f) => { end = f; });
  const form = h('form', { method: 'post', class: 'board sheet1', novalidate: true, 'data-name': prefs.name, 'aria-labelledby': 'step-t', onsubmit: async (e) => {
    e.preventDefault(); if (busy) return; busy = true; next.setAttribute('aria-busy', 'true'); err.textContent = '';
    try { if ((await now.next?.()) !== false) await turn(1); } catch (x) { err.textContent = x.message; no(form); } finally { busy = false; next.removeAttribute('aria-busy'); }
  } }, h('div', { class: 'head1' }, h('p', { class: 'at1' }, marks, count), title, lead), body, err, h('div', { class: 'foot2' }, back, next));
  // Under the keyboard of a phone only the part with the cursor stays in sight.
  body.addEventListener('focusin', (e) => { const g = e.target.closest('.grp'); if (g) for (const x of body.children) x.classList.toggle('on', x === g); });
  async function turn(by) { if (i + by >= list.length) { now.leave?.(); return end(); } const s = await list[i + by](); now?.leave?.(); now = s; i += by; draw(by); }
  function draw(by) {
    err.textContent = ''; const n = i + 1; form.dataset.step = now.id; form.dataset.name = prefs.name; count.textContent = `${n} of ${of}`; fill(marks, Array.from({ length: of }, (_, k) => h('i', { class: k < i ? 'was' : k === i ? 'is' : '' })));
    title.textContent = now.title; fill(lead, now.lead); lead.hidden = !now.lead; fill(body, now.body); body.firstElementChild?.classList.add('on'); back.hidden = i === 0 || now.back === false; next.textContent = now.label || 'Next';
    body.classList.remove('fwd', 'bwd'); void body.offsetWidth; if (by && !still()) body.classList.add(by > 0 ? 'fwd' : 'bwd'); (touch() || !now.first ? title : now.first).focus({ preventScroll: true }); now.shown?.();
  }
  fill(el.querySelector('.porch'), form); el.classList.remove('hello', 'printed'); await turn(0); await over;
}

// ---- 1. The setup code ----
const codeStep = (container) => () => {
  const code = entry('Setup code', h('input', { id: 'setup', name: 'setup', value: st.code, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'next', required: true }));
  return { id: 'code', title: 'Set up your server', first: code.input, lead: 'The setup code shows that this server is yours.', body: [
    h('div', { class: 'grp' }, h('p', {}, container ? 'To see it, run this on the server:' : 'The installer showed it at its end. To see it again, run this on the server (root needs no sudo):'), codeBox(container ? 'docker exec praxel-os praxel-os setup-code' : 'sudo /usr/local/bin/praxel-os setup-code', 'the command')), h('div', { class: 'grp' }, code.el)],
    async next() { st.code = code.input.value.trim(); if (!st.code) { code.say('Type or paste the code'); return false; } try { await api('auth/setup/check', { body: { code: st.code } }); } catch (e) { if (!e.status) throw e; code.say(e.message); code.input.select(); return false; } } };
};

// ---- 2. You ----
/** How good a password is, in words. Its length counts most. */
function strength(p, name) {
  const left = 12 - p.length, low = p.toLowerCase(); if (!p) return [0, 'At least 12 characters. A few words in a row are easy to remember.'];
  if (left > 0) return [0, left === 1 ? 'One more character' : `${left} more characters`];
  if (new Set(low).size < 6 || /(.)\1{3}|1234|abcd|qwert|passwor/.test(low) || (name.trim().length > 2 && low.includes(name.trim().toLowerCase()))) return [1, 'Long enough, but easy to guess'];
  return p.length < 16 ? [2, 'Good. A little longer is better still'] : [3, 'Strong'];
}
/** A new password: the field, three boxes and a word about how good it is. */
function newWord(label, name = () => '') {
  const f = secret(label, { id: 'new-password', auto: 'new-password', enter: 'next', help: ' ' }), boxes = h('span', { class: 'marks', 'aria-hidden': 'true' }), words = h('span', {}), said = h('span', { class: 'sr', role: 'status' }); let t;
  f.input.setAttribute('passwordrules', 'minlength: 12;'); f.input.minLength = 12; f.input.value = st.word; f.hint.classList.add('good1'); fill(f.hint, boxes, words); f.el.append(said);
  const tell = () => { const [n, w] = strength(f.input.value, name()); fill(boxes, [1, 2, 3].map((k) => h('i', { class: k <= n ? 'was' : '' }))); words.textContent = w; clearTimeout(t); t = setTimeout(() => { said.textContent = f.input.value ? w : ''; }, 900); }; f.input.addEventListener('input', tell); tell();
  return { ...f, tell, ok() { const v = f.input.value, left = 12 - v.length; if (left <= 0) { f.show(false); return true; } f.say(v ? `${left} more character${left > 1 ? 's' : ''}, please` : 'Choose a password'); return false; } };
}
/** Any photo as a square of 256 dots, small enough to send. */
async function square(file) {
  let img; try { img = await createImageBitmap(file); } catch { throw new Error('That picture could not be read. Use a JPEG, PNG or WebP file'); }
  const s = Math.min(img.width, img.height), c = h('canvas', { width: 256, height: 256 }), x = c.getContext('2d'), as = (type, q) => new Promise((r) => c.toBlob(r, type, q));
  x.fillStyle = '#FBF6EA'; x.fillRect(0, 0, 256, 256); x.imageSmoothingQuality = 'high'; x.drawImage(img, (img.width - s) / 2, (img.height - s) * .36, s, s, 0, 0, 256, 256); img.close(); // faces are mostly above the middle
  const b = await as('image/webp', .88); return b?.type === 'image/webp' ? b : as('image/jpeg', .9); // Safari only writes JPEG
}
/** The pictures in one row that turns, beside the one that is chosen. */
function pictures(name) {
  const drawn = art.FACES || Object.keys(art.PEOPLE).map((k) => [k, k[0].toUpperCase() + k.slice(1)]), big = h('div', { class: 'big1' }), row = h('div', { class: 'row1', role: 'group', 'aria-label': 'Your picture' }); let at = 0, per = 6, url = '';
  const letter = h('button', { type: 'button', 'aria-label': 'The first letter of your name' }), own = h('button', { type: 'button', 'aria-label': 'A photo from this device', title: 'A photo from this device' }), file = h('input', { type: 'file', accept: 'image/*', hidden: true, onchange: async () => { const [f] = file.files; file.value = ''; if (f) try { st.photo = await square(f); st.face = 'photo'; draw(); } catch (e) { bad.textContent = e.message; } } }), bad = h('small', { class: 'bad1', role: 'alert' });
  const all = [letter, own, ...drawn.map(([id, n]) => h('button', { type: 'button', 'data-f': `drawn:${id}`, 'aria-label': n, title: n, onclick: () => { st.face = `drawn:${id}`; draw(); } }, face({ face: `drawn:${id}` })))];
  const prev = ib('chevron-left', 'Pictures before these', () => { at--; lay(); }), next = ib('chevron-right', 'More pictures', () => { at++; lay(); });
  letter.onclick = () => { st.face = ''; draw(); }; own.onclick = () => { bad.textContent = ''; if (st.photo && st.face !== 'photo') { st.face = 'photo'; draw(); } else file.click(); };
  const blob = () => { if (!st.photo) return ''; if (!url) url = URL.createObjectURL(st.photo); return url; }, shape = (f) => (f === 'photo' ? face({ kept: blob() }) : f || name().trim() ? face({ ...me, name: name(), face: f }) : h('span', { class: 'face' }, icon('user')));
  function draw() { if (url) { URL.revokeObjectURL(url); url = ''; } fill(big, shape(st.face)); fill(letter, shape('')); fill(own, st.photo ? shape('photo') : h('span', { class: 'face' }, icon('camera'))); for (const b of all) b.setAttribute('aria-pressed', String(b === letter ? !st.face : b === own ? st.face === 'photo' || st.face.startsWith('own') : b.dataset.f === st.face)); }
  /** As many as there is room for. */
  function lay() { const w = row.clientWidth; if (w) per = Math.max(3, Math.floor((w + 5) / 54)) * (row.clientHeight > 96 ? 2 : 1); const n = Math.ceil(all.length / per); at = Math.min(Math.max(0, at), n - 1); fill(row, all.slice(at * per, at * per + per)); prev.disabled = !at; next.disabled = at >= n - 1; prev.hidden = next.hidden = n < 2; }
  new ResizeObserver(lay).observe(row); draw(); lay(); const i = all.findIndex((b) => b.getAttribute('aria-pressed') === 'true'); if (i > 0) { at = Math.floor(i / per); lay(); }
  return { draw, el: h('div', { class: 'grp face2' }, big, h('div', { class: 'reel' }, h('span', { class: 'cap1' }, 'Your picture'), h('div', { class: 'turn1' }, prev, row, next), bad, file)) };
}
/** Sends the picture and the name, when they are not what the server has already. */
async function sendMe(name) {
  if (st.face === 'photo' && st.photo) { await api('me/picture', { method: 'POST', raw: st.photo }); st.photo = null; }
  const f = st.face === 'photo' || st.face.startsWith('own') ? undefined : st.face; await api('me', { method: 'PUT', body: { ...(name !== undefined && { name }), ...(f !== undefined && { face: f }) } });
  await whoAmI(); st.face = me.face;
}
const nameField = (help) => entry('Your name', h('input', { id: 'name', name: 'name', value: st.name, autocomplete: 'name', autocapitalize: 'words', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'next', maxlength: 40, oninput: (e) => { st.name = e.target.value; } }), help);
const youStep = () => {
  const name = nameField('Shown on the door. You may leave it empty.'), pic = pictures(() => name.input.value), user = h('input', { type: 'text', name: 'username', autocomplete: 'username', hidden: true, value: st.name || 'owner' });
  if (me.id) { name.input.addEventListener('input', pic.draw); return { id: 'you', title: 'This is you', first: name.input, back: false, body: [h('div', { class: 'grp' }, name.el), pic.el, h('p', { class: 'grp okay1' }, icon('check'), 'Your account is made, and your password is set.')], async next() { try { await sendMe(st.name.trim()); } catch (e) { if (e.status !== 400 && e.status !== 409) throw e; name.say(e.message); return false; } } }; }
  const word = newWord('Your password', () => name.input.value); name.input.addEventListener('input', () => { pic.draw(); word.tell(); user.value = name.input.value.trim() || 'owner'; });
  return { id: 'you', title: 'This is you', first: name.input, label: 'Create my account', body: [h('div', { class: 'grp' }, name.el), pic.el, h('div', { class: 'grp' }, user, word.el)], leave() { st.word = word.input.value; }, async next() {
    if (!word.ok()) return false;
    try { await api('auth/setup', { body: { code: st.code, password: word.input.value, name: st.name.trim(), face: st.face.startsWith('drawn:') ? st.face : '' } }); } catch (e) { if (/name/i.test(e.message) && e.status !== 403) { name.say(e.message); return false; } throw e; }
    word.input.value = ''; await whoAmI(); if (st.face === 'photo') await sendMe().catch(() => { st.face = ''; }); // the account counts. The picture can wait until Settings
    load(await api('prefs'), 'owner'); prefs.steps.at = 'place'; save(); await flush(); st.machine = null;
  } };
};

// ---- 3. Place and time ----
/** Browsers still say some names that newer servers do not know. */
const NEW = { 'Etc/UTC': 'UTC', 'Asia/Calcutta': 'Asia/Kolkata', 'Asia/Saigon': 'Asia/Ho_Chi_Minh', 'Asia/Katmandu': 'Asia/Kathmandu', 'Asia/Rangoon': 'Asia/Yangon', 'Europe/Kiev': 'Europe/Kyiv', 'America/Godthab': 'America/Nuuk', 'Atlantic/Faeroe': 'Atlantic/Faroe', 'America/Buenos_Aires': 'America/Argentina/Buenos_Aires', 'America/Catamarca': 'America/Argentina/Catamarca', 'America/Cordoba': 'America/Argentina/Cordoba', 'America/Jujuy': 'America/Argentina/Jujuy', 'America/Mendoza': 'America/Argentina/Mendoza', 'America/Indianapolis': 'America/Indiana/Indianapolis', 'America/Louisville': 'America/Kentucky/Louisville', 'America/Coral_Harbour': 'America/Atikokan', 'Africa/Asmera': 'Africa/Asmara', 'Pacific/Truk': 'Pacific/Chuuk', 'Pacific/Ponape': 'Pacific/Pohnpei', 'Pacific/Enderbury': 'Pacific/Kanton' };
const OLD = Object.fromEntries(Object.entries(NEW).map(([a, b]) => [b, a])), today = (z) => NEW[z] || z, city = (z) => z.split('/').at(-1).replaceAll('_', ' '), here = () => today(Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC');
/** A name this browser can tell the time of. */
const tells = (z) => { try { format({ timeZone: z }); return z; } catch { return OLD[z] || 'UTC'; } };
let zones = null; const lands = new Map();
function allZones() { try { return zones ??= [...new Set(['UTC', ...Intl.supportedValuesOf('timeZone').map(today)])].sort((a, b) => city(a).localeCompare(city(b))); } catch { return zones = [...new Set([here(), 'UTC'])]; } }
/** Which land a city is in, so that both can be searched. Browsers take a second for all of them, so it is done in small pieces while somebody reads. */
async function learn(alive) {
  if (lands.size || !Intl.DisplayNames) return; const names = new Intl.DisplayNames('en', { type: 'region' }), A = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ'; lands.set('UTC', '');
  for (const a of A) { await wait(30); if (!alive()) { lands.clear(); return; } for (const b of A) { const n = names.of(a + b); if (!n || n === a + b || n === 'Unknown Region') continue; try { const l = new Intl.Locale(`und-${a}${b}`); for (const z of l.getTimeZones?.() || l.timeZones || []) if (!lands.get(today(z))) lands.set(today(z), n); } catch { /* an old browser: only cities */ } } }
}
const placeStep = async () => {
  if (!st.machine) st.machine = await api('machine').catch(() => ({ zone: 'UTC', can: {} }));
  if (prefs.steps.at === 'place' && !st.zone) { prefs.clock24 = /h23|h24/.test(new Intl.DateTimeFormat(undefined, { hour: 'numeric' }).resolvedOptions().hourCycle); } // as this device writes it
  const can = st.machine.can?.zone, sure = st.zone || (prefs.steps.at === 'look' ? today(st.machine.zone || 'UTC') : here()); st.zone = can ? sure : today(st.machine.zone || 'UTC');
  const time = h('time', { class: 'num' }), day = h('p', {}), tick = () => { const z = tells(st.zone), d = new Date(); fill(time, bigTime(d, z)[0], h('small', {}, `:${String(d.getSeconds()).padStart(2, '0')}`), bigTime(d, z)[1]); const t = `${format({ timeZone: z, weekday: 'long', day: 'numeric', month: 'long' }).format(d)} in ${city(st.zone)}`; if (day.textContent !== t) day.textContent = t; };
  const input = h('input', { id: 'zone', name: 'zone', type: 'text', role: 'combobox', 'aria-expanded': 'true', 'aria-controls': 'zones', 'aria-autocomplete': 'list', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', placeholder: 'A city or a country', enterkeyhint: 'next' }), find = entry('Where is home?', input), ul = h('ul', { id: 'zones', role: 'listbox', 'aria-label': 'Places' }), said = h('span', { class: 'sr', role: 'status' }); let rows = [], on = 0, alive = true;
  const about = (z) => (z === here() && !input.value ? 'This device' : lands.get(z) || (z.includes('/') && !z.startsWith('Etc/') ? z.split('/').slice(0, -1).join(', ').replaceAll('_', ' ') : 'Everywhere'));
  /** The ones whose name begins with the words come first. */
  const look = () => {
    const w = input.value.trim().toLowerCase().replace(/\s+/g, ' '); if (!w) { const off = (z) => format({ timeZone: tells(z), timeZoneName: 'longOffset' }).formatToParts(new Date()).find((p) => p.type === 'timeZoneName')?.value, mine = [st.zone, here(), today(st.machine.zone || 'UTC')], o = off(here()); let more = []; for (const z of allZones()) { if (mine.includes(z) || z.split('/')[0] !== here().split('/')[0]) continue; if (off(z) === o) more.push(z); if (more.length > 6) break; } return [...new Set([...mine, ...more, 'Europe/London', 'America/New_York'])]; }
    const rank = (z) => { const c = city(z).toLowerCase(), l = (lands.get(z) || '').toLowerCase(), full = `${z} ${OLD[z] || ''}`.replaceAll('_', ' ').toLowerCase(); return c.startsWith(w) ? 0 : l.startsWith(w) ? 1 : ` ${c} ${l}`.includes(` ${w}`) ? 2 : full.includes(w) || l.includes(w) ? 3 : 9; };
    return allZones().map((z) => [rank(z), z]).filter(([r]) => r < 9).sort((a, b) => a[0] - b[0]).map(([, z]) => z);
  };
  const room = () => Math.max(1, Math.floor((ul.clientHeight + 2) / (ul.firstElementChild?.offsetHeight || 44)));
  function draw(keep) { rows = look(); if (!keep) on = 0; const n = Math.min(rows.length, room() || 3), from = Math.max(0, Math.min(on - n + 1, rows.length - n)); fill(ul, rows.slice(from, from + n).map((z, k) => h('li', { id: `z${from + k}`, role: 'option', 'aria-selected': String(z === st.zone), class: from + k === on ? 'on' : '', onclick: () => take(from + k) }, h('b', { class: 'cut' }, city(z)), h('span', { class: 'cut muted' }, about(z)), h('span', { class: 'num' }, bigTime(new Date(), tells(z))))), !rows.length && h('li', { class: 'none1', role: 'option', 'aria-disabled': 'true' }, 'No such place. Try a larger city nearby')); if (rows.length) input.setAttribute('aria-activedescendant', `z${on}`); else input.removeAttribute('aria-activedescendant'); }
  function take(k) { if (!rows[k]) return; st.zone = rows[k]; input.value = ''; draw(); tick(); said.textContent = `${city(st.zone)} it is`; }
  input.addEventListener('input', () => { draw(); said.textContent = rows.length ? `${rows.length} places` : 'No such place'; });
  input.addEventListener('keydown', (e) => { if (e.isComposing) return; const d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) { e.preventDefault(); if (rows.length) { on = (on + d + rows.length) % rows.length; draw(true); } } else if (e.key === 'Enter' && rows[on] && rows[on] !== st.zone) { e.preventDefault(); take(on); } else if (e.key === 'Escape' && input.value) { input.value = ''; draw(); } });
  const eyes = new ResizeObserver(() => draw(true)); let t;
  const style = h('div', { class: 'grp how2' }, h('span', { class: 'cap1', id: 'how-t' }, 'The clock shows'), seg([[false, '1:00 pm'], [true, '13:00']], !!prefs.clock24, (v) => { prefs.clock24 = v; save(); tick(); if (can) draw(true); }, 'The clock shows'));
  return { id: 'place', title: 'Place and time', first: can ? input : null, lead: can ? 'So that backups and tasks run when you expect them.' : null, body: [h('div', { class: 'grp dial1', 'aria-hidden': 'true' }, time, day), style, can ? h('div', { class: 'grp seek2' }, find.el, ul, said) : h('p', { class: 'grp muted' }, 'PraxelOS runs in a container here. The time zone is set on the machine below it.')],
    shown() { tick(); t = setInterval(tick, 1000); if (can) { eyes.observe(ul); draw(); learn(() => alive).then(() => { if (alive && ul.isConnected) draw(true); }); } }, leave() { alive = false; clearInterval(t); eyes.disconnect(); },
    async next() {
      if (can && st.zone !== today(st.machine.zone)) { const set = (zone) => api('machine', { body: { zone } }); try { st.machine = await set(st.zone); } catch (e) { if (e.status !== 400 || !OLD[st.zone]) throw e; st.machine = await set(OLD[st.zone]); } }
      prefs.steps.at = 'look'; save(); await flush();
    } };
};

// ---- 4. The look ----
const lookStep = (label) => async () => {
  const { osCards } = await import('./look.js'), box = h('div', { class: 'grp looks1' }), light = h('div', { class: 'grp how2' });
  const draw = () => { const had = box.contains(document.activeElement); fill(box, osCards(draw, true)); if (had) box.querySelector('[aria-pressed=true]')?.focus({ preventScroll: true }); fill(light, h('span', { class: 'cap1' }, 'Colours'), seg([['paper', 'Light'], ['slate', 'Dark'], ['auto', 'Like this device']], prefs.theme, (v) => { prefs.theme = v; save(); draw(); light.querySelector('[aria-pressed=true]')?.focus({ preventScroll: true }); }, 'Colours')); const f = document.querySelector('.sheet1'); if (f) f.dataset.name = prefs.name; }; draw();
  return { id: 'look', title: 'How should it look?', lead: 'Each one changes the bars, the windows and the icons. This page wears it at once.', label, first: box.querySelector('[aria-pressed=true]'), body: [box, light], async next() { save(); } };
};

// ---- 5. Getting ready ----
/** The wallpaper of the chosen look has arrived. */
async function hung(most = 8000) { for (const end = Date.now() + most; Date.now() < end; await wait(120)) { const l = [...document.querySelectorAll('#wall img')], i = l.at(-1); if (prefs.wallpaper.kind === 'plain' || (i?.complete && i.naturalWidth)) return; } }
/** Everything the desktop needs, each step ticked when it is done. `prepare` asks for the apps. Answers what it said and the scene, which hides the desktop until it stands. */
async function ready(did, prepare) {
  prefs.steps.at = ''; const s = stage({ title: 'Getting ready', text: 'Your desktop opens in a moment.', sign: 'Opening', once: true, steps: [...did.map(([id, w]) => [id, w, 'done']), ['save', 'Saving your settings'], ['wall', 'Drawing your wallpaper'], ['apps', 'Reading your apps']] });
  const step = async (id, work) => { s.step(id, 'now'); const [r] = await Promise.all([work(), wait(still() ? 0 : 220)]); s.step(id, r === false ? 'fail' : 'done'); }; let given;
  save(); await step('save', async () => { await flush(); return !unsaved(); }); apply(); await step('wall', hung); await step('apps', async () => { given = prepare(); const [apps] = await Promise.all([given.apps, given.addons]); return apps !== null; }); return { given, scene: s };
}
const drop = (el, uncover) => { uncover(); el.stop?.(); el.remove(); };

/** The whole first start on a server without an account. */
export async function welcome({ container }, prepare) {
  const el = await hello(), uncover = cover(); await steps(el, [codeStep(container), youStep, placeStep, lookStep('Open my desktop')], 0, 5);
  const r = await ready(done(), prepare); drop(el, uncover); return r;
}
const done = () => [['me', 'Your account is made'], ...(st.machine?.can?.zone ? [['zone', `The clock is set to ${city(st.zone)}`]] : [])];
/** Goes on in the middle, or greets somebody who signs in for the first time. `word` is the password they just typed. */
export async function goOn(word, prepare) {
  const owner = me.role === 'owner', el = porch('first', false), uncover = cover(); clear(); document.body.append(el); st.name = me.name; st.face = me.face;
  if (owner) await steps(el, [() => ({}), youStep, placeStep, lookStep('Open my desktop')], prefs.steps.at === 'look' ? 3 : 2, 5);
  else await steps(el, [ownStep(word), faceStep, lookStep('Open my desktop')], me.fresh ? 0 : prefs.steps.at === 'wear' ? 2 : 1, 3);
  const r = await ready(owner ? done() : [['me', 'Your password is set']], prepare); drop(el, uncover); return r;
}

// ---- Somebody new on a server that is set up ----
/** Whoever made the account knows its first password. It opens nothing but this step. */
const ownStep = (word) => () => {
  const old = !word && secret('The password you were given', { id: 'current-password', auto: 'current-password', enter: 'next' }), next = newWord('Your own password', () => me.name), user = h('input', { type: 'text', name: 'username', autocomplete: 'username', hidden: true, value: me.name });
  return { id: 'own', title: me.name ? `Hello, ${me.name}` : 'Hello', first: old ? old.input : next.input, lead: 'Choose a password of your own. Whoever made your account knows the one you have now.', body: [old && h('div', { class: 'grp' }, user, old.el), h('div', { class: 'grp' }, !old && user, next.el)].filter(Boolean), async next() {
    if (old && !old.input.value) { old.say('Type the password you were given'); return false; } if (!next.ok()) return false;
    try { await api('auth/password', { body: { current: word || old.input.value, password: next.input.value } }); } catch (e) { if (e.status === 400) { next.say(e.message); return false; } if (word && e.status === 401) word = ''; throw e; }
    await whoAmI(); prefs.steps.at = 'face'; save(); await flush();
  } };
};
const faceStep = () => {
  const name = nameField('Others on this server see it too.'), pic = pictures(() => name.input.value); name.input.addEventListener('input', pic.draw);
  return { id: 'face', title: 'This is you', first: name.input, back: false, body: [h('div', { class: 'grp' }, name.el), pic.el], async next() { if (!st.name.trim()) { name.say('Type your name'); return false; } try { await sendMe(st.name.trim()); } catch (e) { if (e.status !== 400 && e.status !== 409) throw e; name.say(e.message); return false; } prefs.steps.at = 'wear'; save(); await flush(); } };
};
