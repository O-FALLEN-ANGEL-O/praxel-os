// Settings, Server: its name, its clock, and when it restarts.
import { h, fill, btn, api, load, dialog, toast, doing, note, seg } from '../core.js';
import { S, power } from '../shell.js';
import { format, bigTime } from '../clock.js';
import { card } from '../look.js';
import { goTo } from './you.js';

/** Browsers still say the old names of some places, which a server may no longer know. */
const NOW = { 'Asia/Calcutta': 'Asia/Kolkata', 'Asia/Katmandu': 'Asia/Kathmandu', 'Asia/Rangoon': 'Asia/Yangon', 'Asia/Saigon': 'Asia/Ho_Chi_Minh', 'Europe/Kiev': 'Europe/Kyiv', 'America/Buenos_Aires': 'America/Argentina/Buenos_Aires', 'America/Catamarca': 'America/Argentina/Catamarca', 'America/Cordoba': 'America/Argentina/Cordoba', 'America/Jujuy': 'America/Argentina/Jujuy', 'America/Mendoza': 'America/Argentina/Mendoza', 'America/Indianapolis': 'America/Indiana/Indianapolis', 'America/Louisville': 'America/Kentucky/Louisville', 'America/Godthab': 'America/Nuuk', 'America/Coral_Harbour': 'America/Atikokan', 'Africa/Asmera': 'Africa/Asmara', 'Atlantic/Faeroe': 'Atlantic/Faroe', 'Pacific/Truk': 'Pacific/Chuuk', 'Pacific/Ponape': 'Pacific/Pohnpei', 'Pacific/Enderbury': 'Pacific/Kanton', UTC: 'Etc/UTC' };
const today = (z) => NOW[z] || z, here = () => today(Intl.DateTimeFormat().resolvedOptions().timeZone);
/** "Asia/Ho_Chi_Minh" as people say it: "Ho Chi Minh, Asia". */
const say = (z) => (z === 'Etc/UTC' ? 'UTC, world time' : z.split('/').reverse().join(', ').replace(/_/g, ' '));
const known = (z) => { try { Intl.DateTimeFormat('en', { timeZone: z }); return true; } catch { return false; } };
const zones = () => ['Etc/UTC', ...new Set((Intl.supportedValuesOf?.('timeZone') || [here()]).map(today))].filter((z, i, l) => l.indexOf(z) === i);
/** What was typed or chosen, as the name a server knows: "kolkata", "Kolkata, Asia" and "Asia/Kolkata" are the same place. */
function place(text, all) {
  const t = text.trim().toLowerCase().replace(/_/g, ' '); if (!t) return '';
  return all.find((z) => say(z).toLowerCase() === t || z.toLowerCase().replace(/_/g, ' ') === t) || all.find((z) => say(z).toLowerCase().startsWith(`${t},`)) || (all.filter((z) => say(z).toLowerCase().includes(t)).length === 1 && all.find((z) => say(z).toLowerCase().includes(t))) || '';
}

// ---- Later ----
const min = (d) => Math.max(1, Math.ceil((d - Date.now()) / 6e4)); // whole minutes, and never before the time that was said
const nextThree = () => { const d = new Date(); d.setHours(3, 0, 0, 0); if (d - Date.now() < 6e4) d.setDate(d.getDate() + 1); return d; };
const clockAt = (d, timeZone) => { const [t, half] = bigTime(d, timeZone); return `${t}${half ? ` ${half.textContent}` : ''}`; };
const dayAt = (d) => { const n = Math.round((new Date(d).setHours(12, 0, 0, 0) - new Date().setHours(12, 0, 0, 0)) / 864e5); return n === 0 ? 'today' : n === 1 ? 'tomorrow' : format({ weekday: 'long' }, 'en').format(d); };
const span = (s) => { const m = Math.max(1, Math.round(s / 60)), hr = Math.floor(m / 60), d = Math.floor(hr / 24), one = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`; return d ? `${one(d, 'day')} ${hr % 24 ? one(hr % 24, 'hour') : ''}`.trim() : hr ? `${one(hr, 'hour')}${m % 60 ? ` ${one(m % 60, 'minute')}` : ''}` : one(m, 'minute'); };
/** A chooser for the day and the time, by the clock of this device. */
function later(plan, zone) {
  const days = [...Array(7)].map((_, i) => { const d = new Date(); d.setDate(d.getDate() + i); return d; }), t = nextThree();
  const day = h('select', { id: 'on-day', name: 'day', onchange: () => tell() }, days.map((d, i) => h('option', { value: String(i), selected: d.toDateString() === t.toDateString() }, i < 2 ? ['Today', 'Tomorrow'][i] : format({ weekday: 'long', day: 'numeric', month: 'long' }, 'en').format(d)))), time = h('input', { id: 'at-time', name: 'time', type: 'time', required: true, value: '03:00', oninput: () => tell() });
  const when = () => { const [hr, m] = time.value.split(':').map(Number), d = new Date(days[+day.value]); d.setHours(hr, m, 0, 0); return d; };
  const out = h('p', { class: 'muted small', role: 'status' }); let what = 'reboot';
  const tell = () => { time.setCustomValidity(''); const d = time.value && when(); out.textContent = !d ? '' : d <= Date.now() ? 'That time has passed.' : `In ${span((d - Date.now()) / 1000)}${known(zone) && zone !== here() ? `. On the server it is ${clockAt(d, zone)} then` : ''}.`; };
  dialog({ title: 'Restart or shut down later', body: [h('div', { style: { 'margin-bottom': '14px' } }, seg([['reboot', 'Restart'], ['shutdown', 'Shut down']], what, (v) => { what = v; }, 'What to do')), h('div', { class: 'pair' }, h('div', { class: 'field' }, h('label', { for: 'on-day' }, 'Day'), day), h('div', { class: 'field' }, h('label', { for: 'at-time' }, 'Time'), time)), out],
    actions: [{ label: 'Plan it', main: true, run: async () => { if (when() <= Date.now()) { time.setCustomValidity('Choose a time that is still to come'); time.reportValidity(); return false; } await plan(what, when()); } }] }); tell();
}

export const machineTab = () => {
  const box = h('div', { class: 'stack' }), all = zones();
  /** Asks again, and puts the keyboard where the next thing to press is. */
  const get = async (next) => { await load(box, () => api('machine'), draw); if (next) setTimeout(() => goTo(box.querySelector(next))); };
  const change = (ctl, body, said) => doing(ctl, async () => { const m = await api('machine', { body }), at = `#${ctl.closest('form')?.querySelector('input').id || 'zone'}`; fill(box, draw(m)); setTimeout(() => goTo(box.querySelector(at))); toast(said(m)); });
  const draw = (m) => {
    if (S.info.hostname) S.info.hostname = m.hostname;
    const off = m.now * 1000 - Date.now(), at = () => new Date(Date.now() + off), z = m.zone, real = known(z) ? z : 'UTC', far = Math.abs(off) > 9e4;
    // ---- Name
    const name = h('input', { id: 'host', name: 'hostname', value: m.hostname, required: true, maxlength: 63, pattern: '[A-Za-z0-9]([A-Za-z0-9\\-]*[A-Za-z0-9])?', title: 'Letters, numbers and hyphens', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'done', 'aria-describedby': 'host-help', oninput: () => { rename.disabled = name.value.trim() === m.hostname; } }), rename = h('button', { type: 'submit', class: 'btn', disabled: true }, 'Rename');
    const named = m.can.name ? h('form', { class: 'field', onsubmit: (e) => { e.preventDefault(); change(rename, { hostname: name.value.trim() }, (n) => `The server is called ${n.hostname} now`); } }, h('label', { for: 'host' }, 'Name on the network'), h('div', { class: 'with1' }, name, rename), h('small', { id: 'host-help' }, 'Changes what the terminal and your other devices call it. Addresses and apps stay as they are.'))
      : [h('p', {}, h('b', {}, m.hostname)), h('p', { class: 'muted' }, 'PraxelOS runs in a container here. The name belongs to the computer around it, so change it there.')];
    // ---- Clock
    const big = h('time', { class: 'big' }), day = h('span', { class: 'muted' }), tick = () => { fill(big, bigTime(at(), real)); day.textContent = `${format({ weekday: 'long', day: 'numeric', month: 'long', timeZone: real }).format(at())} in\u00a0${say(z).split(',')[0]}`; };
    let more = () => {}; tick(); const each = setInterval(() => { if (big.isConnected) { tick(); more(); } else clearInterval(each); }, 1000);
    const there = h('small', { id: 'zone-help', role: 'status' }), zone = h('input', { id: 'zone', name: 'zone', list: 'all-zones', value: say(z), required: true, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'done', 'aria-describedby': 'zone-help', onfocus: () => zone.select(), oninput: () => look() }), use = h('button', { type: 'submit', class: 'btn', disabled: true }, 'Use it');
    const look = () => { zone.setCustomValidity(''); const to = place(zone.value, all); use.disabled = !zone.value.trim() || to === z; there.textContent = !to ? 'Type a city, such as Kolkata or Berlin' : to === z ? 'Copies at night, scheduled tasks and logs go by this clock. An app keeps the zone it was installed with.' : `There it is ${clockAt(at(), known(to) ? to : 'UTC')} now.`; };
    const setZone = (to, ctl) => change(ctl, { zone: to }, () => `The clock shows the time in ${say(to).split(',')[0]} now`);
    const clock = [(m.synced === false || far) && note(far ? `This device and the server are ${span(Math.abs(off) / 1000)} apart. One of the two clocks is wrong.` : 'Nothing compares this clock with the internet. It can drift, and then codes for signing in stop working. In the terminal, timedatectl set-ntp true switches that on.', 'warn'),
      h('div', { class: 'cols1' }, h('div', { class: 'clock1' }, h('div', {}, big, day), m.synced === false || far ? h('span', { class: 'chip warn' }, 'Not checked') : m.synced && h('span', { class: 'chip ok' }, 'On time')), h('div', {}, m.can.zone ? h('form', { class: 'field', onsubmit: (e) => { e.preventDefault(); const to = place(zone.value, all); if (!to) { zone.setCustomValidity('There is no such place in the list. Try the largest city near you'); zone.reportValidity(); return; } setZone(to, use); } }, h('label', { for: 'zone' }, 'Time zone'), h('div', { class: 'with1' }, zone, use), h('datalist', { id: 'all-zones' }, all.map((x) => h('option', { value: say(x) }))), there) : h('p', { class: 'muted' }, m.can.name ? 'This system has no list of time zones. Install the package tzdata, then open this page again.' : 'PraxelOS runs in a container here. Its clock follows the computer around it, and the setting TZ of the container says the time zone.'),
      m.can.zone && here() !== z && btn(`Use the one of this device, ${say(here()).split(',')[0]}`, (e) => setZone(here(), e.currentTarget), { icon: 'clock' })))];
    if (m.can.zone) look();
    // ---- Power
    const plan = async (action, d) => { if (d <= Date.now()) throw new Error('That time has passed'); const l = await api('power', { body: { action, in: min(d) } }); toast(`${action === 'reboot' ? 'Restart' : 'Shutdown'} planned`); get('.plan1 .btn'); return l; }, p = m.planned, when = p && new Date(p.at * 1000 - off);
    const three = nextThree(), now = [btn('Restart now', () => power('reboot'), { icon: 'rotate-cw' }), btn('Shut down now', () => power('shutdown'), { icon: 'power', kind: 'danger' })];
    const what = h('b', {}), soon = h('p', {}), put = (e, t) => { if (e.textContent !== t) e.textContent = t; };
    if (p) (more = () => { if (Date.now() > +when + 9e4) { more = () => {}; get(); return; } put(what, `${p.action === 'reboot' ? 'Restarts' : 'Shuts down'} ${dayAt(when)} at ${clockAt(when)}`); put(soon, `In ${span((when - Date.now()) / 1000)}. ${p.action === 'reboot' ? 'Every app stops, then starts again.' : 'It stays off until somebody switches it on.'}`); })();
    const run = !m.can.power ? h('p', { class: 'muted' }, 'PraxelOS runs in a container here and cannot restart the computer around it. Do that there. The container alone starts again with docker restart and its name.')
      : p ? [h('div', { class: 'plan1' }, h('div', { class: 'grow' }, what, soon), btn('Call it off', (e) => doing(e.currentTarget, async () => { await api('power', { body: { action: 'cancel' } }); toast('Called off. Nothing happens'); get('.line.under1 .btn'); }))), h('div', { class: 'acts1' }, now)]
        : [h('div', { class: 'acts1' }, now), h('div', { class: 'line under1' }, h('div', { class: 'grow' }, 'While you sleep', h('p', {}, 'Your apps come back by themselves.')), h('div', { class: 'acts1' }, btn(`Restart ${three.getDate() === new Date().getDate() || new Date().getHours() > 11 ? 'tonight' : 'tomorrow'} at 3`, (e) => doing(e.currentTarget, () => plan('reboot', nextThree())), { icon: 'moon' }), btn('Another time', () => later(plan, z))))];
    return [card('Name', named), card('Clock', clock), card(p ? 'Planned' : 'Restart and shut down', run)];
  };
  get(); return box;
};
