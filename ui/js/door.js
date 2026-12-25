// The door: signing in, and the lock that comes down over the desktop and closes nothing.
import { h, fill, icon, api, dropKey, link, mine } from './core.js';
import { prefs, flush, apply } from './prefs.js';
import { bigTime, longDay } from './clock.js';
import { canPasskey, usePasskey } from './passkey.js';
import { me, face, whoAmI } from './me.js';
import { shutter, cover, onStage } from './stage.js';
import { still } from './motion.js';
import { zoom } from './zoom.js';
import { takeKey, hideKey } from './key.js';
import { tell, hears } from './tabs.js';

// ---- The people this device remembers ----
const KEY = 'praxel-people', MOST = 6;
/** Who signed in here before, in the order they first came. The page before the sign-in knows nobody else. */
export function known() { try { return JSON.parse(localStorage.getItem(KEY)).filter((p) => typeof p?.id === 'string').slice(0, MOST); } catch { return []; } }
const keep = (l) => { try { localStorage.setItem(KEY, JSON.stringify(l)); } catch { /* private mode: it asks for the name again */ } };
/** The own picture in small, at most 8 KB: before the sign-in the server shows it to nobody. */
async function small() {
  try {
    const img = await createImageBitmap(await (await fetch(link('me/picture'), { headers: mine() })).blob()), c = h('canvas', { width: 96, height: 96 }), x = c.getContext('2d'); x.imageSmoothingQuality = 'high'; x.drawImage(img, 0, 0, 96, 96);
    for (const [type, q] of [['webp', .85], ['webp', .6], ['jpeg', .8], ['jpeg', .55], ['jpeg', .3]]) { const t = c.toDataURL(`image/${type}`, q); if (t.length <= 8192) return t; }
  } catch { /* then the first letter stands there */ }
  return '';
}
/** Notes who is inside, for the next time. */
export async function remember() {
  if (!me.id) return; const p = { id: me.id, name: me.name, face: me.face, seen: Date.now() }, old = known().find((x) => x.id === p.id);
  if (p.face.startsWith('own')) p.kept = old?.face === p.face && old.kept || await small();
  const l = known(), i = l.findIndex((x) => x.id === p.id); if (i < 0) l.push(p); else l[i] = p;
  while (l.length > MOST) l.splice(l.indexOf(l.reduce((a, b) => (b.seen < a.seen ? b : a))), 1);
  keep(l);
}

// ---- What the door is made of ----
/** The closed door with something on it. */
export function porch(cls, hush, ...kids) { const s = shutter(hush), e = h('main', { id: 'login', class: `door ${cls}` }, s, h('div', { class: 'porch' }, kids)); e.stop = s.stop; return e; }
let ids = 0;
/** A field with its name above and its help below. `say` puts a complaint there, which goes when somebody types. */
export function entry(label, input, help) {
  const id = input.id ||= `in${++ids}`, bad = h('small', { class: 'bad1', id: `${id}-e`, role: 'alert' }), hint = help && h('small', { id: `${id}-h` }, help); if (hint) input.setAttribute('aria-describedby', hint.id);
  const say = (t) => { bad.textContent = t; if (t) { input.setAttribute('aria-invalid', 'true'); input.setAttribute('aria-describedby', hint ? `${bad.id} ${hint.id}` : bad.id); input.focus({ preventScroll: true }); } else { input.removeAttribute('aria-invalid'); if (hint) input.setAttribute('aria-describedby', hint.id); else input.removeAttribute('aria-describedby'); } };
  input.addEventListener('input', () => { if (bad.textContent) say(''); });
  return { input, say, hint, el: h('div', { class: 'field' }, h('label', { for: id }, label), input, bad, hint) };
}
/** The same for a password, with a button that shows it and a word about Caps Lock. */
export function secret(label, { id = 'pw', auto, help, enter = 'done' } = {}) {
  const input = h('input', { type: 'password', id, name: id === 'pw' ? 'password' : id, autocomplete: auto, autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', enterkeyhint: enter, required: true }), f = entry(label, input, help), caps = h('small', { class: 'caps', role: 'status' });
  const see = h('button', { type: 'button', class: 'ib', 'aria-label': 'Show password', title: 'Show password', 'aria-pressed': 'false', onclick: () => show(input.type === 'password') }, icon('eye'));
  const show = (on) => { input.type = on ? 'text' : 'password'; see.setAttribute('aria-pressed', String(on)); fill(see, icon(on ? 'eye-off' : 'eye')); };
  for (const n of ['keydown', 'keyup']) input.addEventListener(n, (e) => { const t = e.getModifierState?.('CapsLock') ? 'Caps Lock is on' : ''; if (caps.textContent !== t) caps.textContent = t; });
  input.addEventListener('blur', () => { caps.textContent = ''; }); const peek = h('div', { class: 'peek' }); input.before(peek); peek.append(input, see); peek.after(caps);
  return { ...f, show };
}
/** Shakes its head. */
export function no(e) { navigator.vibrate?.(30); if (still()) return; e.classList.remove('shake'); void e.offsetWidth; e.classList.add('shake'); }
/** The time on the door. After two quiet minutes only the time stays, in another place every minute, so that nothing burns into the screen. */
function watch(el, now, asleep) {
  const time = h('time', { class: 'num' }), day = h('div', { class: 'day' }); fill(now, time, day); let seen = Date.now(), dim = false, at = '', last = '';
  const wake = (e) => { if (e?.type === 'pointermove') { const p = `${e.screenX} ${e.screenY}`; if (p === last) return; last = p; } seen = Date.now(); if (!dim) return; dim = false; el.classList.remove('rest'); now.style.translate = ''; };
  const tick = () => {
    const m = `${bigTime().map((x) => x?.textContent ?? x)}`; if (m !== at) { fill(time, bigTime()); day.textContent = longDay(); }
    if (!dim && Date.now() - seen > 120000) { dim = true; at = ''; el.classList.add('rest'); asleep(); }
    if (dim && m !== at) { now.style.translate = ''; const r = now.getBoundingClientRect(), b = el.getBoundingClientRect(), z = zoom(), to = (a, n, w) => (a + 16 + Math.random() * Math.max(0, w - n - 32)); now.style.translate = `${(to(b.x, r.width, b.width) - r.x) / z}px ${(to(b.y, r.height, b.height) - r.y) / z}px`; }
    at = m;
  };
  tick(); const t = setInterval(tick, 1000), on = ['pointermove', 'pointerdown', 'keydown', 'touchstart', 'wheel']; for (const n of on) addEventListener(n, wake, { capture: true, passive: true });
  return () => { clearInterval(t); for (const n of on) removeEventListener(n, wake, { capture: true }); };
}

// ---- The form ----
/** o: { list, several, passkey, over: this is the lock, ready: what has to be finished first, inside(password) }. Answers the door and what to do with it. */
function build(o) {
  let list = o.list, busy = false, why = ''; const latest = () => list.reduce((a, b) => (!a || (b.seen || 0) > (a.seen || 0) ? b : a), null);
  let who = latest(), typed = !who && o.several; // typed: they say who they are
  const err = h('div', { class: 'err', role: 'alert' }), folk = h('div', { class: 'folk' }), more = h('div', { class: 'more' }), told = h('p', { class: 'sr', role: 'status' }), title = h('h1', { class: 'sr' });
  const user = h('input', { type: 'text', name: 'username', autocomplete: 'username', hidden: true, 'aria-hidden': 'true', tabindex: -1 }); // a password manager wants to know whose password it is
  const name = entry('Your name', h('input', { id: 'who', autocomplete: 'username', autocapitalize: 'words', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'next', maxlength: 40 }), 'Whoever set up this server can leave it empty.');
  const pw = secret('Password', { auto: 'current-password', enter: 'go' }), code = entry('Six-digit code', h('input', { id: 'code', name: 'code', inputmode: 'numeric', autocomplete: 'one-time-code', enterkeyhint: 'go', maxlength: 8 }), 'From your authenticator app'); code.el.hidden = true;
  const go = h('button', { class: 'btn primary', type: 'submit' }, 'Sign in'), key = h('button', { type: 'button', class: 'btn', onclick: () => run(key, () => usePasskey()) }, icon('fingerprint'), 'Use a passkey');
  const portrait = (p) => (p && (p.name || p.face) ? face(p) : h('span', { class: 'face', 'aria-hidden': 'true' }, icon('user'))), soft = (label, onclick) => h('button', { type: 'button', class: 'soft', onclick }, label), called = (p) => p.name || (p.id === 'owner' ? 'Owner' : 'You');
  /** The first word above the others, so that a long name does not break in the middle of a word. */
  const lines = (t) => { const [a, ...b] = t.split(' '); return [h('span', { class: 'cut' }, a), ' ', b.length > 0 && h('span', { class: 'cut' }, b.join(' '))]; };
  const note = (t, calm) => { err.classList.toggle('why', !!calm); err.textContent = t; }; // calm: a reason, not a complaint
  /** Shows who is about to sign in, and what goes with it. */
  function draw() {
    const second = !code.el.hidden, many = !o.over && list.length > 1, show = who && (who.name || who.face || o.over);
    title.textContent = o.over ? `${prefs.name} is locked` : `Sign in to ${prefs.name}`;
    name.el.hidden = !typed || second; pw.el.hidden = second; key.hidden = second || !o.passkey || !canPasskey(); user.value = who?.name || 'owner'; user.name = typed ? '' : 'username'; name.input.name = typed ? 'username' : '';
    if (many) {
      const one = (p) => h('label', { class: 'one', title: p?.name }, h('input', { type: 'radio', name: 'person', value: p?.id || '', checked: p === who, onchange: () => { pick(p); told.textContent = p ? called(p) : 'Someone else'; } }), portrait(p), h('span', { class: 'by' }, lines(p ? called(p) : 'Someone else')));
      if (!folk.querySelector('fieldset')) fill(folk, h('fieldset', { onclick: (e) => { const i = e.detail && !e.target.matches('input') && e.target.closest('label')?.querySelector('input'); if (!i) return; e.preventDefault(); if (!i.checked) { i.checked = true; i.dispatchEvent(new Event('change')); } (typed ? name : pw).input.focus({ preventScroll: true }); } }, h('legend', { class: 'sr' }, 'Who is there?'), [...list, null].map(one)));
    } else fill(folk, show && h('div', { class: 'who' }, portrait(who), h('div', { class: 'grow' }, h('b', { class: 'cut' }, called(who)), o.over && h('small', {}, 'Your windows are still open'))));
    fill(more, second && soft('Back to the password', () => { again(); pw.input.focus(); }), !second && !many && show && (!o.over || o.several) && soft('Someone else', () => { pick(null); name.input.focus(); }), !second && !many && !who && list.length === 1 && (list[0].name || list[0].face) && soft(`I am ${called(list[0])}`, () => { pick(list[0]); pw.input.focus(); }),
      o.over ? soft('Sign out', async () => { await o.ready; location.reload(); }) : !second && show && soft(`Forget ${called(who)}`, forget)); more.hidden = !more.childElementCount; form.classList.toggle('many', many);
  }
  function again() { pw.input.value = ''; pw.show(false); pw.say(''); code.input.value = ''; code.say(''); code.el.hidden = true; note(why, true); draw(); }
  function pick(p) { who = p; typed = !p; again(); }
  function forget() { const n = called(who); keep(known().filter((p) => p.id !== who.id)); list = known(); fill(folk); who = latest(); pick(who); typed = !who && o.several; draw(); told.textContent = `This device does not know ${n} any more`; focus(); }
  async function run(b, fn) {
    if (busy) return; busy = true; b.setAttribute('aria-busy', 'true'); note('');
    try { await o.ready; const r = await fn(); if (r !== false) await o.inside(pw.input.value); } catch (x) { note(x.message); no(form); if (b === go) (code.el.hidden ? pw : code).input.select(); } finally { busy = false; b.removeAttribute('aria-busy'); }
  }
  const form = h('form', { method: 'post', class: 'board', novalidate: true, 'data-name': prefs.name, onsubmit: (e) => {
    e.preventDefault(); if (!pw.input.value) { if (document.activeElement === pw.input || !document.activeElement?.matches('.folk input,#who')) pw.say('Type your password'); else pw.input.focus(); return; }
    if (!code.el.hidden && !code.input.value.trim()) return code.say('Type the code from your app');
    pw.show(false); const id = who ? who.id : typed ? name.input.value.trim() : '';
    run(go, async () => { const r = await api('auth/login', { body: { password: pw.input.value, ...(id && { who: id }), ...(!code.el.hidden && { code: code.input.value.replace(/\s/g, '') }) } }).catch((x) => { if (x.status === 401) x.message = `That ${!code.el.hidden ? 'code' : typed && id ? 'name or password' : 'password'} is not right`; throw x; }); if (!r.code_required) return true; code.el.hidden = false; draw(); code.input.focus(); told.textContent = 'Now the code from your authenticator app'; return false; });
  } }, title, folk, name.el, user, pw.el, code.el, err, h('div', { class: 'go' }, go, key), more, told);
  const now = h('section', { class: 'now', 'aria-label': 'Now' }), el = porch(o.over ? 'down' : '', o.over, now, form), stop = watch(el, now, again);
  /** To the first field that wants something. On a touch screen that would bring up the keyboard unasked. */
  function focus() { if (matchMedia('(pointer:coarse)').matches) return; (typed && !name.input.value ? name : pw).input.focus({ preventScroll: true }); }
  draw(); return { el, focus, over: o.over, passkey(v) { o.passkey = v; draw(); }, say(t) { note(why = t, true); }, stop() { stop(); el.stop(); } };
}

// ---- The door on the screen ----
let shown = null;
export const locked = () => !!shown?.over;
/** The door goes up. What is behind it can be used from the first moment on. */
export function rise() {
  const e = shown?.el || document.getElementById('login'); if (!e) return; shown?.stop(); shown = null; e.removeAttribute('id'); e.classList.add('out'); e.inert = true; setTimeout(() => { e.stop?.(); e.remove(); }, still() ? 0 : 540);
}
/** The same without anybody seeing it, because another sheet takes its place. */
export function clear() { const e = shown?.el || document.getElementById('login'); shown?.stop(); shown = null; e?.remove(); }
/** The page before the desktop. `inside` runs with the password when somebody signed in. */
export function signIn({ passkey, several }, inside) { shown = build({ list: known(), several, passkey, inside }); document.body.append(shown.el); shown.focus(); }
/** Signs out and lets the door down over the desktop, in all tabs. The windows and what is written in them stay as they are. */
export async function lock(heard, why) {
  if (shown || onStage() || !me.id) return; if (heard !== true) tell('lock', me.id); hideKey(); const back = document.activeElement, { id, role } = me, was = mine(), give = cover(still() ? 0 : 600), mine1 = { ...me, kept: known().find((p) => p.id === id)?.kept };
  // A bad connection must not hold up the way back in. What was not saved by then is saved after it.
  const out = () => fetch('/api/auth/logout', { method: 'POST', headers: was, signal: AbortSignal.timeout(5000), keepalive: true }).then((r) => r.status < 500, () => false); let left = false;
  const o = { list: [mine1], several: me.several, over: true, inside: () => inside() };
  o.ready = (async () => { await Promise.race([flush().catch(() => {}), new Promise((f) => setTimeout(f, 4000))]); left = await out(); dropKey(); })();
  const inside = async (heard1) => {
    await whoAmI(); const other = me.id !== id;
    // The page loads again. The browser may ask about words nobody saved, and then somebody may choose to stay.
    if (other || me.role !== role || me.fresh) { me.id = id; location.reload(); await new Promise((f) => setTimeout(f, 4000)); throw new Error(other ? 'Another desktop is open under this door. Load this page again to get to yours.' : 'What you may do here has changed. Load this page again to go on.'); }
    rise(); give(); apply(); if (back?.isConnected && back !== document.body) back.focus({ preventScroll: true }); remember(); if (heard1 !== true) tell('in', id); document.dispatchEvent(new Event('signed-in'));
  };
  const it = shown = build(o); shown.open = () => o.ready.then(() => { takeKey(); return inside(true); });
  document.body.append(shown.el); shown.focus(); if (why) shown.say(why); await o.ready;
  // Without a connection the server has not heard of the lock yet. It hears of it as soon as it answers.
  for (; shown === it; await new Promise((f) => setTimeout(f, 4000))) {
    const p = await api('public').catch(() => null); if (!p || shown !== it) continue; it.passkey(p.passkey); if (left) break;
    o.ready = out().then((v) => { left = v; }); await o.ready; if (left) break;
  }
}
// One sign-in for all tabs: what happens to it in one of them happens in the others.
hears('lock', (who) => { if (who === me.id) lock(true); }); hears('in', (who) => { if (!locked()) { if (shown) location.reload(); } else if (who === me.id) shown.open().catch(() => {}); });
