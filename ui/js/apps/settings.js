import { h, fill, icon, api, btn, ago, bytes, seg, load, menu, toast, oops, dialog, field, thing, isPhone, codeBox } from '../core.js';
import { register, S, facts, project, catalogue, signOut, power, launch } from '../shell.js';
import { prefs, save } from '../prefs.js';
import { lookTab, homeTab, line, card } from '../look.js';
import { gallery } from '../widgets.js';
import { addPasskey, canPasskey } from '../passkey.js';
import { qrPicture } from '../qr.js';
import { guest } from '../me.js';
import { updating } from '../stage.js';
import { youTab, password } from './you.js';
import { peopleTab } from './people.js';
import { machineTab } from './machine.js';
import { keysTab } from './keys.js';

const CHANNELS = {
  ntfy: ['ntfy', [['to', 'Topic address', 'https://ntfy.sh/a-long-name-only-you-know', 'Install the ntfy app and subscribe to the same topic. Anyone who knows the name can read it.']], 'Access token, if the topic needs one'],
  telegram: ['Telegram', [['to', 'Chat id', '123456789', 'Write to your bot once, then ask @userinfobot for your id']], 'Bot token from @BotFather'],
  email: ['Email', [['to', 'Send to', 'you@example.com'], ['server', 'Mail server', 'smtps://smtp.gmail.com:465'], ['user', 'Your address at that server', 'you@gmail.com']], 'App password'],
  whatsapp: ['WhatsApp', [['to', 'Your phone number', '919876543210', 'With country code'], ['server', 'Phone number id', '', 'From WhatsApp in your Meta developer app. WhatsApp only delivers these within 24 hours of your last message to that number.']], 'Access token'],
  webhook: ['Webhook', [['to', 'Address', 'https://discord.com/api/webhooks/...', 'Works with Discord and Slack too']], 'Bearer token, if it needs one'],
};
function addChannel(done) {
  let kind = 'ntfy', inputs = {}, secret; const box = h('div');
  const draw = () => { const [, fields, sec] = CHANNELS[kind]; inputs = {}; secret = h('input', { type: 'password', autocomplete: 'off', required: ['telegram', 'email', 'whatsapp'].includes(kind) }); fill(box, fields.map(([k, l, ph, help]) => field(l, inputs[k] = h('input', { required: true, placeholder: ph, spellcheck: false, autocapitalize: 'off' }), help)), field(sec, secret, 'Stored encrypted on your server')); };
  draw();
  dialog({ title: 'Send messages to', body: [h('div', { class: 'wrapseg', style: { 'margin-bottom': '14px' } }, seg(Object.entries(CHANNELS).map(([k, v]) => [k, v[0]]), kind, (k) => { kind = k; draw(); }, 'Service')), box], actions: [{ label: 'Send a test and save', main: true, run: async () => { await api('messages', { body: { kind, secret: secret.value, ...Object.fromEntries(Object.entries(inputs).map(([k, e]) => [k, e.value.trim()])) } }); toast('Test message sent'); done(); } }] });
}
/** Pages about the server itself. Who only has some of its apps does not get them. */
const OURS = ['messages', 'people', 'machine'];
const TABS = {
  you: ['You', 'user', youTab],
  look: ['Look', 'palette', lookTab],
  home: ['Home', 'layout-grid', (redo) => homeTab(redo, { catalogue, gallery })],
  keys: ['Keyboard', 'keyboard', keysTab],
  messages: ['Messages', 'bell', (redo) => {
    const box = h('div', { class: 'stack' });
    load(box, () => api('messages'), (m) => {
      const l = m.limits, lim = (k, t) => { const out = h('span', { class: 'num', style: { width: '44px', 'text-align': 'right' } }, `${l[k]}%`); return h('label', { class: 'line' }, h('span', { class: 'grow' }, t), h('input', { type: 'range', min: 50, max: 100, value: String(l[k]), style: { width: '40%' }, oninput: (e) => { l[k] = +e.target.value; out.textContent = `${l[k]}%`; }, onchange: () => api('messages', { method: 'PUT', body: l }).catch(oops) }), out); };
      return [card('Where to send them', h('p', { class: 'muted' }, 'Everything shows in PraxelOS first. Add a service to hear about problems when it is closed.'), m.channels.map((c) => h('div', { class: 'line' }, h('div', { class: 'grow' }, CHANNELS[c.kind]?.[0] || c.kind, h('p', { class: 'cut' }, c.to)), btn('Remove', async () => { await api(`messages/${c.id}`, { method: 'DELETE' }).catch(oops); redo(); }))), h('div', { style: { 'margin-top': '10px' } }, btn('Add a service', () => addChannel(redo), { icon: 'plus' }))),
        card('Tell me when', lim('cpu', 'The processor is above'), lim('mem', 'Memory is above'), lim('disk', 'A disk is above'), h('p', { class: 'muted small', style: { 'margin-top': '8px' } }, 'This holds for all your servers. You are also told when a server stops answering, a service or backup fails, or a certificate is about to end.'))];
    });
    return box;
  }],
  security: ['Security', 'lock', (redo) => {
    const box = h('div', { class: 'stack' });
    load(box, () => Promise.all([api('auth'), api('passkeys'), guest() ? null : api('devices')]), ([a, keys, devs]) => [
      card('Password', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'Changing it signs out your other devices.'), btn('Change password', () => password(redo))),
      card('Two-step sign-in', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, a.totp ? 'On. Signing in needs a code from your authenticator app.' : guest() ? 'Recommended: a password alone can be guessed or seen.' : 'Strongly recommended if you reach PraxelOS over the internet: this page controls your whole server.'), a.totp ? btn('Turn off', () => { const p = h('input', { type: 'password', autocomplete: 'current-password', required: true, autofocus: true }); dialog({ title: 'Turn off two-step sign-in?', body: field('Password', p), actions: [{ label: 'Turn off', kind: 'danger', main: true, run: async () => { await api('auth/totp/disable', { body: { current: p.value } }); redo(); } }] }); }, { kind: 'danger' }) : btn('Turn on', async () => {
        try { const t = await api('auth/totp', { method: 'POST' }); const p = h('input', { type: 'password', autocomplete: 'current-password', required: true }), c = h('input', { inputmode: 'numeric', autocomplete: 'one-time-code', required: true, placeholder: '123456', autofocus: !isPhone() });
          dialog({ title: 'Two-step sign-in', body: [h('div', { class: 'scan1' }, !isPhone() && qrPicture(t.uri, 'Code for your authenticator app'), h('div', {}, h('p', {}, isPhone() ? 'Open it in your authenticator app, or type this key there:' : 'Scan this with the authenticator app on your phone, or type this key there:'), h('p', { class: 'mono pickall under1' }, t.secret.match(/.{1,4}/g).join(' ')), h('p', { class: 'under1' }, h('a', { href: t.uri }, 'Open in authenticator app')))), field('Code it shows', c), field('Your password', p)], actions: [{ label: 'Turn on', main: true, run: async () => { await api('auth/totp/enable', { body: { current: p.value, code: c.value } }); toast('Two-step sign-in is on'); redo(); } }] }); } catch (e) { oops(e); }
      }, { kind: 'primary' })),
      card('Passkeys', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, canPasskey() ? 'Sign in with your fingerprint, face or PIN instead of the password.' : 'Passkeys need https or localhost, so open PraxelOS that way to add one.'), keys.map((k) => h('div', { class: 'line' }, h('div', { class: 'grow' }, k.name, h('p', {}, `For ${k.host}, added ${ago(k.created)}`)), btn('Remove', async () => { await api(`passkeys/${k.id}`, { method: 'DELETE' }).catch(oops); redo(); }))), canPasskey() && btn('Add a passkey', () => { const n = h('input', { value: device(navigator.userAgent), required: true, maxlength: 40 }), p = h('input', { type: 'password', autocomplete: 'current-password', required: true, autofocus: true }); dialog({ title: 'Add a passkey', body: [field('Your password', p), field('Name', n)], actions: [{ label: 'Continue', main: true, run: async () => { await addPasskey(p.value, n.value); toast('Passkey added'); redo(); } }] }); }, { icon: 'fingerprint' })),
      devs && card('Widget devices', h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'For the Praxel Widgets app on Windows. A device key can only read the numbers it shows.'), devs.map((x) => h('div', { class: 'line' }, h('div', { class: 'grow' }, x.name, h('p', {}, `Added ${ago(x.created)}`)), btn('Remove', async () => { await api(`devices/${x.id}`, { method: 'DELETE' }).catch(oops); redo(); }))), btn('Add a device', () => { const n = h('input', { value: 'My PC', required: true, maxlength: 40, autofocus: true }); dialog({ title: 'Add a device', body: field('Name', n), actions: [{ label: 'Make a key', main: true, run: async () => { const r = await api('devices', { body: { name: n.value } }); redo(); dialog({ title: 'Device key', body: [h('p', { class: 'muted', style: { 'margin-bottom': '10px' } }, 'Paste it into the settings of Praxel Widgets. It is shown only once.'), h('p', { class: 'mono card', style: { 'user-select': 'all', 'overflow-wrap': 'anywhere' } }, r.token)] }); } }] }); }, { icon: 'plus' })),
      card('Signed-in devices', a.sessions.map((s) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'cut' }, device(s.agent)), h('p', {}, s.current ? 'This device' : `Active ${ago(s.seen)}`)), s.current ? btn('Sign out', signOut) : btn('Remove', async () => { await api(`auth/sessions/${s.id}`, { method: 'DELETE' }).catch(oops); redo(); }))))]);
    return box;
  }],
  people: ['People', 'users', peopleTab],
  machine: ['Server', 'server', machineTab],
  about: ['About', 'info', () => {
    const box = h('div', { class: 'stack' }); load(box, () => (S.info.version ? S.info : facts()), about); return box;
  }],
};
function about(i) {
    const o = i.oracle, m = S.metrics, home = i.systemd === false, get = !home && i.installer && `curl -fsSL ${i.installer} | ${i.root ? '' : 'sudo '}bash`, news = project('releases/'), docker = project('blob/main/docs/docker.md');
    return [h('div', { class: 'hero' }, thing('launcher'), h('div', {}, h('h1', {}, prefs.name), h('p', { class: 'muted' }, `PraxelOS ${i.version}`), h('div', { class: 'under1' }, !guest() && btn('First steps', () => { prefs.steps.on = true; save(); launch('start'); })))),
      card('This server', [['Name', i.hostname], ['System', i.os], ['Processor', i.cores && `${i.cpu || (i.arch === 'aarch64' ? 'Arm' : i.arch)}, ${i.cores} cores`], ['Memory', m?.mem && bytes(m.mem.total)], ['Kernel', i.kernel], ['Docker', !guest() && (i.docker || 'Not running')], ['PraxelOS runs as', i.user], ['Addresses', i.ips?.join(', ')], ['Its data is in', i.data]].filter((x) => x[1]).map(([k, v]) => h('div', { class: 'line', style: { 'min-height': '38px' } }, h('span', { class: 'muted', style: { width: '130px', flex: 'none' } }, k), h('span', { style: { 'overflow-wrap': 'anywhere' } }, v)))),
      o && card('Oracle Cloud', [['Instance', o.name], ['Shape', `${o.shape}, ${o.ocpus} OCPU, ${o.memory_gb} GB`], ['Region', o.region]].map(([k, v]) => h('div', { class: 'line', style: { 'min-height': '38px' } }, h('span', { class: 'muted', style: { width: '130px', flex: 'none' } }, k), v))),
      !guest() && card('A newer version', h('p', {}, home ? ['PraxelOS runs in a container here. ', docker ? h('a', { href: docker, target: '_blank', rel: 'noopener' }, 'The guide for Docker') : 'docs/docker.md in the project', ' says how to bring a newer version. Your data stays.'] : get ? 'Run this to bring PraxelOS up to date. Settings, apps and data stay. Terminals close when it restarts, except those that are kept.' : 'Run the command you installed PraxelOS with again. Settings, apps and data stay.'), get && codeBox(get, 'the command'),
        get && h('div', { class: 'acts1 under1' }, btn('Run it in the Terminal', () => { launch('terminal', { run: { name: 'Update PraxelOS', text: get, enter: true, keep: 'update' } }); updating({ oracle: !!o }); }, { icon: 'terminal' }), news && h('a', { class: 'btn', href: news, target: '_blank', rel: 'noopener' }, 'What is new'))),
      !guest() && card('Power', h('div', { style: { display: 'flex', gap: '8px', 'flex-wrap': 'wrap' } }, btn('Restart server', () => power('reboot'), { icon: 'rotate-cw' }), btn('Shut down', () => power('shutdown'), { icon: 'power', kind: 'danger' }), btn('Plan it for later', () => launch('settings', { tab: 'machine' }), { icon: 'clock' }))),
      h('p', { class: 'muted small' }, 'Drawings and wallpapers were made for PraxelOS. The names of other systems in Settings only say what a look resembles; they belong to their owners, who have no part in PraxelOS. It includes the typefaces Barlow, Inter, JetBrains Mono, Noto Sans and Roboto (OFL) and Ubuntu Sans (UFL), xterm.js (MIT), Lucide signs (ISC) and app marks from Simple Icons (CC0). Inspired by ServerUI (Apache 2.0). ', h('a', { href: '/licences.txt', target: '_blank', rel: 'noopener' }, 'All parts and their licences'))];
}
const device = (a) => `${/Edg/.test(a) ? 'Edge' : /Firefox/.test(a) ? 'Firefox' : /Chrome/.test(a) ? 'Chrome' : /Safari/.test(a) ? 'Safari' : 'Browser'} on ${/Android/.test(a) ? 'Android' : /iPhone|iPad/.test(a) ? 'iPhone or iPad' : /Windows/.test(a) ? 'Windows' : /Mac/.test(a) ? 'Mac' : /Linux/.test(a) ? 'Linux' : 'another device'}`;

register({ id: 'settings', name: 'Settings', icon: 'settings', colors: ['#8E8E93', '#3a3a3f'], w: 820, h: 620, guests: true, words: 'theme wallpaper dock password security about customize account people time zone keyboard shortcuts', render(ctx) {
  const has = () => Object.entries(TABS).filter(([k]) => !guest() || !OURS.includes(k)), real = (t) => (has().some(([k]) => k === t) ? t : 'you');
  let tab = real(ctx.payload?.tab || 'look'), wrote = false;
  const side = h('nav', { class: 'side sets', 'aria-label': 'Settings' }), box = h('div', { class: 'scroll' });
  /** In a low room the list of pages is behind one button (ui/css/people.css). */
  const here = () => h('button', { type: 'button', class: 'here1', 'aria-haspopup': 'menu', 'aria-label': `${TABS[tab][0]}, choose another page`, onclick: (e) => menu(has().map(([k, [n, ic]]) => ({ label: n, icon: ic, on: k === tab, run: () => show(k) })), e.currentTarget) }, icon(TABS[tab][1]), h('span', { class: 'grow' }, TABS[tab][0]), icon('chevron-down'));
  const show = (t, keep) => { const y = box.scrollTop, held = side.contains(document.activeElement); tab = t; wrote = false; fill(side, here(), has().map(([k, [n, ic]]) => h('button', { type: 'button', 'aria-current': String(k === tab), onclick: () => show(k) }, icon(ic), h('span', {}, n)))); fill(box, h('div', { class: 'pad stack' }, TABS[tab][2](() => show(tab, true)))); box.scrollTop = keep ? y : 0; if (held) for (const b of side.querySelectorAll('.here1,[aria-current=true]')) b.focus({ preventScroll: true }); };
  ctx.onpayload = (p) => p.tab && show(real(p.tab));
  // Another device changed something. Words that were written here and not saved yet stay.
  const far = (e) => { if (e.detail === 'far' && !wrote) show(tab, true); }; document.addEventListener('prefs', far); ctx.onClose(() => document.removeEventListener('prefs', far));
  box.addEventListener('input', (e) => { if (e.target.matches('textarea,input:not([type=range],[type=checkbox],[type=color])')) wrote = true; });
  ctx.body.style.overflow = 'hidden'; ctx.body.append(h('div', { class: 'split' }, side, box)); show(tab);
} });
