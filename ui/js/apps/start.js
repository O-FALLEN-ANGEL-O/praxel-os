// First steps: what is worth doing on a new server. They stay on the desktop until they are put away.
import { h, fill, thing, api, btn, ib, toast, oops, load, dialog, seg, codeBox, isPhone } from '../core.js';
import { register, launch, S, facts } from '../shell.js';
import { prefs, save, store } from '../prefs.js';
import { qrPicture } from '../qr.js';
import { say } from './system.js';
import { download } from './files.js';

const far = () => !['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);
/** Opened under another address than the server's own: then other devices reach it too. */
export function arrived() { if (far() && !prefs.steps.far) { prefs.steps.far = Date.now(); store(); } }
/** The file that opens every stored password. */
export function keepKey(path) { download(path); prefs.steps.key = Date.now(); store(); toast('Keep secret.key away from your backups'); }

const STEPS = [
  { id: 'lock', thing: 'lock', name: 'Lock the door', text: 'So far the password alone opens this server. Let it ask for a code from your phone, too.', then: 'The password alone does not open this server.', act: 'Open Security', run: () => launch('settings', { tab: 'security' }) },
  { id: 'key', thing: 'people', name: 'Keep the key', text: 'One small file opens every password stored here. You need it if this server ever breaks.', then: 'It belongs in a password manager or on a stick, not next to the backups.', act: 'Download it', again: ['download', 'Download the key again'], run: (s) => keepKey(s.key) },
  { id: 'copies', thing: 'backups', name: 'Copies while you sleep', text: 'Choose what is copied at night, and how many copies stay.', then: 'PraxelOS copies by itself. Download one now and then.', act: 'Set a time', run: () => launch('backups', { plan: true }) },
  { id: 'app', thing: 'store', name: 'Install your first app', text: 'Photos, films, notes or a website, each with one click.', then: 'It stands on your desktop, or only under My apps if it has no page of its own.', act: 'Open the App Store', run: () => launch('store') },
  { id: 'far', thing: 'phone', name: 'Open it on your phone', text: 'From anywhere, without opening the server to everyone.', then: 'Other devices reach this server.', act: 'Show me how', again: ['smartphone', 'How other devices reach it'], run: () => reach() },
];

register({ id: 'start', name: 'First steps', icon: 'footprints', colors: ['#C24A32', '#93392A'], w: 720, h: 580, words: 'welcome tour begin getting started guide phone tailscale tunnel key', render(ctx) {
  const box = h('div', { class: 'scroll' }), told = h('p', { class: 'sr', role: 'status' }); ctx.body.append(box, told);
  let was = '';
  const away = () => {
    prefs.steps.on = false; save(); ctx.close();
    toast('First steps are put away. Settings, About brings them back', { action: 'Undo', run: () => { prefs.steps.on = true; save(); launch('start'); } });
  };
  const draw = (s) => {
    const l = STEPS.filter((x) => x.id !== 'key' || s.key), done = (x) => !!(x.id in s && x.id !== 'key' ? s[x.id] : prefs.steps[x.id]), left = l.filter((x) => !done(x)), n = l.length - left.length;
    if (n) told.textContent = `${n} of ${l.length} done`;
    return h('div', { class: 'pad stack' },
      left.length ? say(n ? `${n} of ${l.length} done` : 'Your server is ready', n ? 'Take the rest in any order.' : `${l.length === 5 ? 'Five' : 'Four'} short things make it safe and useful. Take them in any order.`, prefs.steps.on && btn('Put this away', away)) : say('That was everything', 'Your server is locked, copied and within reach.', btn('Put this away', away, { kind: 'primary' })),
      h('ul', { class: 'steps1' }, l.map((x) => h('li', { class: 'line step1', 'data-step': x.id }, thing(x.thing), h('div', { class: 'grow' }, h('h3', {}, x.name), h('p', {}, done(x) ? x.then : x.text)),
        done(x) ? h('div', { class: 'ok1' }, h('span', { class: 'stamp ok' }, 'Done'), x.again && ib(...x.again, () => act(x, s))) : btn(x.act, () => act(x, s), { kind: x === left[0] ? 'primary' : '' })))));
  };
  const act = (x, s) => { x.run(s); if (x.id === 'key') show(s); };
  /** Draws again only when something was done, and leaves the keyboard where it was. */
  const show = (s) => {
    const now = JSON.stringify([s, prefs.steps]); if (now === was) return; was = now;
    const at = box.contains(document.activeElement) && document.activeElement.closest('[data-step]')?.dataset.step;
    fill(box, draw(s)); if (at) (box.querySelector(`[data-step="${at}"] button`) || box.querySelector('.steps1 .btn') || box.querySelector('button'))?.focus({ preventScroll: true });
  };
  const get = () => api('steps').then(show, () => {}); // the desktop itself says when the server does not answer
  load(box, () => api('steps'), (s) => { was = JSON.stringify([s, prefs.steps]); return draw(s); }).then(() => { ctx.every(4000, get); });
  ctx.onfocus = () => { if (was) get(); };
} });

/** Two ways to this server from anywhere, and a code to scan once there is an address. */
async function reach() {
  if (!S.info.version) try { await facts(); } catch (e) { oops(e); return; }
  const su = S.info.root ? '' : 'sudo ', port = String(S.info.listen || '').split(':').pop() || '7700', body = h('div'), d = { shut: () => box.close() };
  const steps = (...l) => h('ol', { class: 'how1' }, l.map((x, i) => h('li', { 'data-whole': Array.isArray(x) && x.length > 2 ? null : '', 'data-n': i + 1 }, x))), p = (...t) => h('p', {}, t);
  const tail = `curl -fsSL https://tailscale.com/install.sh | sh && ${su}tailscale up && ${su}tailscale serve --bg ${port}`;
  const home = 'Choose Add to Home Screen in the menu of its browser, and PraxelOS opens like an app.';
  const ways = {
    here: () => [p('Scan this with your phone. It has to be in the same network as this device, or in your Tailscale network, unless this is a public address.'), h('div', { class: 'scan1' }, qrPicture(location.origin, `Code for ${location.origin}`), h('b', { class: 'wrap1' }, location.origin)), p(home)],
    tail: () => [p('A private network of your own devices. Nobody else can even see the server.'), steps(
      [p('Run this on the server. It installs Tailscale and shows a link to sign in, for a new account also one that switches on https. Then PraxelOS has an address.'), codeBox(tail, 'the command'), S.info.systemd === false ? p('PraxelOS runs in a container here, so this belongs on the server itself, not into the Terminal.') : h('div', { class: 'under1' }, btn('Run it in the Terminal', () => { d.shut(); launch('terminal', { run: { name: 'Tailscale', text: tail, enter: true } }); }, { icon: 'terminal' }))],
      p('Install Tailscale on your phone and sign in with the same account.'),
      p('On the phone open the address the command showed, which ends in .ts.net. ', home))],
    web: () => [p('A web address of your own, such as server.example.com. The domain has to be at Cloudflare.'), steps(
      p('In the Cloudflare dashboard open Networking, Tunnels. Create a tunnel, open it, and copy the Tunnel token on its Overview tab.'),
      [p('Install Cloudflare Tunnel from the App Store and paste the token there.'), h('div', { class: 'under1' }, btn('Show it in the App Store', () => { d.shut(); launch('store', { see: 'cloudflared' }); }, { icon: 'store' }))],
      [p('On the tunnel\'s Routes tab add a route, choose Published application, and let your web address lead to:'), codeBox(`http://localhost:${port}`, 'the address')],
      p('Under Zero Trust, Access controls, Applications let in only your email address. Without that everybody reaches your sign-in page.'))],
  };
  const first = far() && !isPhone() ? 'here' : 'tail', show = (k) => fill(body, h('div', { class: 'stack' }, ways[k]()));
  const box = dialog({ title: 'Open it on your phone', wide: true, body: [h('div', { class: 'wrapseg', style: { 'margin-bottom': '14px' } }, seg([first === 'here' && ['here', 'This address'], ['tail', 'Tailscale'], ['web', 'Cloudflare Tunnel']].filter(Boolean), first, show, 'Way')), body] }); show(first);
}
