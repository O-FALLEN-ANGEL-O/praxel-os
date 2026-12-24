import { h, fill, icon, api, field, thing, dropKey } from './core.js';
import { prefs, setPrefs, load } from './prefs.js';
import { bigTime, longDay } from './clock.js';
import { canPasskey, usePasskey } from './passkey.js';

const root = document.getElementById('root');
/** What to show when the desktop cannot start. */
function trouble(e = {}) {
  document.getElementById('login')?.remove();
  fill(root, h('main', { class: 'notice' }, thing(e.status ? 'broken' : 'unplugged'), h('h1', {}, e.status ? 'PraxelOS could not start' : 'Your server is not answering'), h('p', {}, e.status ? e.message : 'Either this device is offline or the server is. Nothing you did is lost.'), h('button', { type: 'button', class: 'btn primary', onclick: () => location.reload() }, 'Try again')));
}
/** The desktop itself is a file of its own, so that the door shows sooner. It comes while you type your password. */
const desk = () => import('./desk.js').catch(() => { trouble(); return new Promise(() => {}); });
async function enter(first) {
  const early = (path) => api(path).catch(() => null), given = { apps: early('apps?last=1'), addons: early('plugins') };
  const [p, { start, firstLook }] = await Promise.all([api('prefs'), desk()]);
  load(p);
  document.getElementById('login')?.classList.add('out');
  setTimeout(() => document.getElementById('login')?.remove(), 430);
  await start(given);
  if (first) setTimeout(firstLook, 500); // when the door has gone up
}
/** The door: the time on the wall, and a form below its name plate. The same place as the desktop, not another page. */
function signIn(setup, passkey, container) {
  document.getElementById('login')?.remove();
  const err = h('div', { class: 'err', role: 'alert' }), time = h('time', { class: 'num' }), day = h('div', { class: 'day' });
  const tick = () => { fill(time, bigTime()); day.textContent = longDay(); }; tick(); const t = setInterval(tick, 5000);
  const pw = h('input', { type: 'password', name: 'password', id: 'pw', autocomplete: setup ? 'new-password' : 'current-password', required: true, minlength: setup ? 12 : null });
  const code = h('input', { name: 'code', inputmode: 'numeric', autocomplete: 'one-time-code' }), codeRow = h('div', { hidden: true }, field('Six-digit code', code, 'From your authenticator app'));
  const first = h('input', { name: 'setup', autocomplete: 'off', autocapitalize: 'off', spellcheck: false, required: setup });
  const user = h('input', { type: 'text', name: 'username', autocomplete: 'username', value: 'owner', hidden: true, 'aria-hidden': 'true', tabindex: -1 });
  const go = h('button', { class: 'btn primary', type: 'submit' }, setup ? 'Create my account' : 'Sign in');
  const inside = async () => { clearInterval(t); await enter(setup); };
  const form = h('form', { method: 'post', 'data-name': prefs.name, onsubmit: async (e) => {
    e.preventDefault(); go.disabled = true; err.textContent = '';
    try {
      const r = setup ? await api('auth/setup', { body: { code: first.value, password: pw.value } }) : await api('auth/login', { body: { password: pw.value, code: code.value } });
      if (r.code_required) { codeRow.hidden = false; code.required = true; code.focus(); return; }
      await inside();
    } catch (x) {
      err.textContent = x.message; form.classList.remove('shake'); void form.offsetWidth; form.classList.add('shake'); navigator.vibrate?.(30);
      if (!setup) (codeRow.hidden ? pw : code).select();
    } finally { go.disabled = false; }
  } }, setup ? [h('h1', {}, 'Set up your server'), h('p', {}, container ? 'To see the setup code, run this on the server:' : 'The installer showed a setup code at its end. To see it again, run this on the server (root needs no sudo):', h('code', {}, container ? 'docker exec praxel-os praxel-os setup-code' : 'sudo /usr/local/bin/praxel-os setup-code')), field('Setup code', first)] : h('h1', { class: 'sr' }, `Sign in to ${prefs.name}`),
  user, field(setup ? 'New password' : 'Password', pw, setup && 'At least 12 characters. A few random words work well.'), codeRow, err,
  h('div', { class: 'go' }, go, !setup && passkey && canPasskey() && h('button', { type: 'button', class: 'btn', onclick: async (e) => { const b = e.currentTarget; b.disabled = true; err.textContent = ''; try { await usePasskey(); await inside(); } catch (x) { err.textContent = x.message; } finally { b.disabled = false; } } }, icon('fingerprint'), 'Use a passkey')));
  document.body.append(h('main', { id: 'login', class: setup ? 'first' : '' }, h('section', { class: 'now', 'aria-label': 'Now' }, time, day), form));
  if (!matchMedia('(pointer:coarse)').matches) (setup ? first : pw).focus();
}
document.addEventListener('signed-out', () => { dropKey(); location.reload(); });
async function boot() {
  try {
    const p = await api('public');
    let text = 100; try { text = JSON.parse(localStorage.getItem('praxel-look'))?.text || 100; } catch { /* first visit */ } // this device remembers how large you read
    // Your own pictures stay private until you sign in; a drawn scene may show.
    setPrefs({ v: 3, name: p.name, theme: p.theme, paint: p.paint, accent: p.accent, os: p.os, clock24: p.clock24, wallpaper: p.wallpaper, textSize: text });
    if (p.setup) return signIn(true, false, p.container);
    if (p.inside) await enter(); else signIn(false, p.passkey);
  } catch (e) {
    trouble(e);
  }
}
// Someone may be asked by a stranger to paste a "fix" here. That would hand over the whole server.
console.log('%cStop.', 'font:600 40px Barlow Condensed,sans-serif;color:#C24A32'); console.log('%cThis window is for developers. If someone told you to paste something here, they are trying to take over your server.', 'font:16px sans-serif');
if ('serviceWorker' in navigator) navigator.serviceWorker.register('/sw.js').catch(() => {});
boot();
