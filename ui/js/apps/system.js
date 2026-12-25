// Services, Containers, Network, Updates, Schedule, Servers and Activity.
import { h, fill, api, q, btn, ib, bytes, dur, seg, load, doing, confirm, toast, oops, empty, dialog, field, note, menu, loading, isPhone } from '../core.js';
import { register, launch, S, jobStarted, power } from '../shell.js';
import { prefs } from '../prefs.js';
import { INKS, mix } from '../art.js';
import { gauge, spark } from '../faces.js';

const col = (...k) => h('div', { class: 'scroll col' }, k);
const logBox = (t) => { const p = h('pre', { class: 'log', tabindex: 0 }, t || 'Nothing logged'); setTimeout(() => { p.scrollTop = 1e9; }); return p; };
const showLog = (title, get, kinds) => {
  const box = h('div', { class: 'frame1' }), read = (k) => { fill(box); load(box, () => get(k), (r) => logBox(r.text)); };
  dialog({ title, wide: true, body: [kinds && h('div', { style: { 'margin-bottom': '10px' } }, seg(kinds, kinds[0][0], read, 'Show')), box] }); read(kinds?.[0][0]);
};
const lamp = (k) => h('i', { class: `lamp ${k}`, 'aria-hidden': 'true' });
/** The top of a page: what is so today, one line about it, and what you can do. */
export const say = (title, text, ...acts) => h('div', { class: 'lead1' }, h('div', {}, h('b', { role: 'heading', 'aria-level': '2' }, title), text && h('p', {}, text)), acts.length > 0 && h('div', { class: 'acts' }, acts));
export const clockTime = (hr, m = 0) => new Date(2023, 0, 1, hr, m).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', hour12: !prefs.clock24 });

// ---- Services ----
register({ id: 'services', name: 'Services', icon: 'cog', w: 860, h: 600, words: 'systemd daemon start stop logs', render(ctx) {
  let text = '', only = 'running', list = [];
  const box = col();
  const draw = () => {
    const v = list.filter((s) => (only === 'all' || (only === 'failed' ? s.active === 'failed' : s.active === 'active')) && `${s.name} ${s.about}`.toLowerCase().includes(text));
    fill(box, v.length ? h('div', {}, v.map((s) => {
      const n = s.name.replace(/\.service$/, ''), on = s.active === 'active', bad = s.active === 'failed', once = s.sub === 'exited';
      const act = (action) => async () => { try { await api('services', { body: { name: s.name, action } }); toast(`${n}: done`); } catch (e) { oops(e); } get(); };
      const stop = () => confirm(`Stop ${n}?`, 'Anything that depends on it stops working until you start it again.', 'Stop', act('stop'));
      const lever = h('input', { type: 'checkbox', class: 'hide-s', checked: on, 'aria-label': `${n} runs`, onchange: () => { if (on) { lever.checked = true; stop(); } else act('start')(); } });
      return h('div', { class: 'row' }, lamp(on ? 'on' : bad ? 'bad' : ''), h('div', { class: 'grow' }, h('div', { class: 'name1' }, n), h('div', { class: 'muted small cut' }, s.about)),
        h('span', { class: bad ? 'danger-t small' : 'muted small' }, on ? (once ? 'Finished' : 'Running') : bad ? 'Failed' : 'Stopped'), !once && lever,
        ib('ellipsis', `Actions for ${n}`, (e) => menu([on ? { label: 'Restart', icon: 'rotate-cw', run: act('restart') } : { label: 'Start', icon: 'play', run: act('start') }, on && { label: 'Stop', icon: 'square', run: stop }, null, s.boot === 'enabled' ? { label: 'Do not start with the server', icon: 'power', run: act('disable') } : { label: 'Start with the server', icon: 'power', run: act('enable') }, { label: 'Show log', icon: 'logs', run: () => showLog(`${n} log`, () => api(`logs?${q({ unit: s.name })}`)) }], e.currentTarget)));
    })) : only === 'failed' && !text ? empty('done', 'No service has failed', 'If one stops by itself, you are told and it shows up here.') : empty('search', 'No service matches'));
  };
  const get = () => load(box, () => api('services'), (r) => { list = r; setTimeout(draw); return loading(); });
  ctx.body.append(h('div', { class: 'bar' }, seg([['running', 'Running'], ['failed', 'Failed'], ['all', 'All']], only, (v) => { only = v; draw(); }, 'Show'), h('span', { class: 'grow' }), h('input', { type: 'search', placeholder: 'Find a service', 'aria-label': 'Find a service', oninput: (e) => { text = e.target.value.toLowerCase(); draw(); } }), btn('Server log', () => showLog('Server log', (k) => api(`logs${k}`), [['', 'Everything'], ['?errors=1', 'Only errors']]), { icon: 'logs' })), box);
  get();
} });

// ---- Containers ----
/** Containers of one app get the same paint, and the next app the next one, so they can be told apart from across the yard. */
const PAINT = ['sea', 'brick', 'pine', 'slate', 'moss', 'umber'];
const paintOf = (n) => { const b = INKS[PAINT[n % PAINT.length]][1]; return { '--c': b, '--d': mix(b, '#1D2529', .32) }; };
register({ id: 'containers', name: 'Containers', icon: 'boxes', w: 880, h: 580, words: 'docker images', render(ctx) {
  let tab = 'c', stats = {}, owners = [];
  const box = col();
  const act = (c, action) => async () => { try { await api('containers', { body: { name: c.name, action } }); toast(`${c.name}: done`); get(); } catch (e) { oops(e); } };
  const crate = (c) => {
    const on = c.state === 'running', s = stats[c.name];
    return h('div', { class: 'crate', style: on || c.state === 'restarting' ? paintOf(owners.indexOf(c.project || c.name)) : { '--c': '#5E6E76', '--d': '#43525A' }, 'data-whole': '' }, h('div', { style: { 'min-width': 0 } }, h('b', { class: 'cut', title: c.name }, c.name.replace(/^praxel-/, '')), h('div', { class: 'sub cut' }, c.image)),
      ib('ellipsis', `Actions for ${c.name}`, (e) => menu([on ? { label: 'Restart', icon: 'rotate-cw', run: act(c, 'restart') } : { label: 'Start', icon: 'play', run: act(c, 'start') }, on && { label: 'Stop', icon: 'square', run: act(c, 'stop') }, on && { label: 'Open Terminal inside', icon: 'terminal', run: () => launch('terminal', { container: c.name }) }, { label: 'Show log', icon: 'logs', run: () => showLog(`${c.name} log`, () => api(`containers/${c.name}/logs`)) }, null, { label: 'Remove', icon: 'trash-2', danger: true, run: () => confirm(`Remove ${c.name}?`, c.project?.startsWith('praxel-') ? 'This belongs to an app from the store. Uninstall it there to remove it cleanly.' : 'Anything it stored outside a volume is lost.', 'Remove', act(c, 'remove')) }], e.currentTarget)),
      h('div', { class: 'foot', title: c.status }, lamp(on ? 'on' : c.state === 'restarting' ? 'warn' : ''), on ? 'Running' : c.state === 'exited' ? 'Stopped' : c.state[0].toUpperCase() + c.state.slice(1), s && h('span', { class: 'num' }, `${s.cpu}, ${s.mem.split(' / ')[0].replace('iB', 'B')}`)));
  };
  const containers = () => load(box, () => api('containers'), (l) => (owners = [...new Set(l.map((c) => c.project || c.name))], l.length ? h('div', { class: 'yard' }, l.map(crate)) : empty('containers', 'The yard is empty', 'Apps from the store run in containers, and they are stacked here.', btn('Open App Store', () => launch('store'), { kind: 'primary' }))));
  const images = () => load(box, () => api('images'), (l) => h('div', { class: 'pad stack' }, say(`${l.length} downloads`, 'Apps are started from these. The ones no app uses only take up space.', btn('Remove unused', () => confirm('Remove unused images?', 'Images no container uses are deleted. App data is not touched. Stopped apps keep theirs.', 'Remove', async () => { jobStarted(await api('images', { method: 'DELETE' }), true); }), { icon: 'trash-2' })),
    h('section', { class: 'card' }, l.map((i) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'cut' }, `${i.name}:${i.tag}`), h('p', {}, i.age)), h('span', { class: 'num' }, i.size))))));
  const get = () => (tab === 'c' ? containers() : images());
  ctx.body.append(h('div', { class: 'bar' }, seg([['c', 'Containers'], ['i', 'Images']], tab, (v) => { tab = v; fill(box); get(); }, 'Show')), box);
  get();
  ctx.every(10000, async () => { try { stats = Object.fromEntries((await api('containers/stats')).map((s) => [s.name, s])); if (tab === 'c' && !document.querySelector('.pop') && !box.contains(document.activeElement)) containers(); } catch { /* shown by the list */ } });
} });

// ---- Network ----
const PORTS = { 22: 'SSH', 25: 'Mail', 53: 'Names (DNS)', 80: 'Web', 443: 'Secure web', 587: 'Mail', 993: 'Mail', 1883: 'MQTT', 3306: 'MariaDB', 5432: 'PostgreSQL', 5353: 'Names nearby (mDNS)', 546: 'Addresses (DHCP)', 6379: 'Redis', 7700: 'PraxelOS', 8096: 'Jellyfin', 8123: 'Home Assistant', 9090: 'Cockpit', 41641: 'Tailscale', 51820: 'WireGuard' };
register({ id: 'network', name: 'Network', icon: 'shield', w: 780, h: 600, words: 'firewall ports open close iptables', render(ctx) {
  const box = col();
  const set = async (b) => { await api('network', { body: b }); toast(b.open ? `Port ${b.port} is open` : `Port ${b.port} is closed`); get(); };
  function add() {
    const port = h('input', { type: 'number', min: 1, max: 65535, required: true, autofocus: true }), proto = h('select', {}, h('option', { value: 'tcp' }, 'TCP (most apps)'), h('option', { value: 'udp' }, 'UDP'));
    dialog({ title: 'Open a port', body: [field('Port', port), field('Type', proto), S.info.oracle && note('Oracle Cloud has a second firewall. Also add an ingress rule for this port in your VCN security list.')], actions: [{ label: 'Open port', main: true, run: () => set({ port: +port.value, proto: proto.value, open: true }) }] });
  }
  const gate = (r, ports) => {
    const by = ports?.find((p) => String(p.port) === r.port && p.proto === r.proto)?.by, mine = r.mine && r.port !== '22', num = parseInt(r.port, 10);
    const lever = h('input', { type: 'checkbox', checked: true, 'aria-label': `Port ${r.port} is open`, onchange: () => { lever.checked = true; confirm(`Close port ${r.port}?`, 'Anything using it from outside stops working.', 'Close port', () => set({ port: num, proto: r.proto, open: false })); } });
    return h('div', { class: 'gate', 'data-whole': '' }, h('div', {}, h('b', { class: 'num' }, r.port, h('small', {}, r.proto.toUpperCase())), h('div', { class: 'name1' }, PORTS[r.port] || by || (mine ? 'Your own rule' : 'A rule of the system'))), h('div', { class: 'foot' }, h('span', { class: 'muted' }, mine ? 'Open' : 'Set by the system'), mine && lever));
  };
  const get = () => load(box, () => api('network'), (n) => h('div', { class: 'pad stack' }, note('Nothing needs to be open when you use a Cloudflare Tunnel or Tailscale. That is the safest way to reach this server.'),
    h('section', { class: 'stack' }, say(n.rules.length === 1 ? 'One open gate' : `${n.rules.length || 'No'} open gates`, 'The ports this server\'s own firewall lets in from outside.', btn('Open a port', add, { icon: 'plus' })), n.rules_error ? note(n.rules_error, 'bad') : n.rules.length > 0 && h('div', { class: 'gates' }, n.rules.map((r) => gate(r, n.ports)))),
    h('section', { class: 'card' }, h('h2', {}, 'Programs listening'), n.ports_error ? note(n.ports_error, 'bad') : h('div', { class: 'cards two' }, n.ports.map((p) => h('div', { class: 'line' }, h('b', { class: 'num', style: { width: '84px' } }, `${p.port} ${p.proto.toUpperCase()}`), h('span', { class: 'grow cut' }, p.by || 'System'), h('span', { class: 'muted small' }, p.local ? 'This server only' : 'All networks')))))));
  ctx.body.append(box); get();
} });

// ---- Updates ----
register({ id: 'updates', name: 'Updates', icon: 'download', w: 760, h: 580, words: 'upgrade security apt software', render(ctx) {
  const box = col();
  const act = (action) => async (e) => doing(e?.currentTarget, async () => jobStarted(await api('updates', { body: { action } }), action === 'upgrade'));
  const part = (title, l) => l.length > 0 && h('section', { class: 'card' }, h('h2', {}, title), h('div', { class: 'cards two' }, l.map((p) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'name1' }, p.name), h('p', { class: 'cut num' }, p.from ? `${p.from} to ${p.to}` : p.to))))));
  const get = () => load(box, () => api('updates'), (u) => {
    const sec = u.packages.filter((p) => p.security), n = u.packages.length, never = u.checked === false;
    return h('div', { class: 'pad stack' }, u.reboot && note(h('div', { class: 'acts1' }, h('span', { class: 'grow' }, 'Restart the server to finish installing updates.'), btn('Restart', () => power('reboot'))), 'warn'),
      say(never ? 'Not checked yet' : n ? `${n} ${n === 1 ? 'update' : 'updates'} waiting` : 'Everything is up to date', sec.length ? `${sec.length === 1 ? 'One closes a security hole' : `${sec.length} close security holes`}, so do not wait long.` : n ? 'None of them is urgent.' : never ? 'This server has no list of new versions so far.' : 'Your server looks for new versions every day.', btn('Check now', act('refresh'), { icon: 'refresh-cw' }), n > 0 && btn('Install all', act('upgrade'), { kind: 'primary' })),
      n ? [part('Close security holes', sec), part(sec.length ? 'The rest' : 'New versions', u.packages.filter((p) => !p.security))] : never ? empty('updates', 'Press Check now', 'The first time takes a minute or two.') : empty('done', 'Nothing to do', 'New versions appear here when they are published.'));
  });
  const done = (e) => { if (e.detail.app === 'system-updates') { fill(box); get(); } };
  document.addEventListener('job-end', done); ctx.onClose(() => document.removeEventListener('job-end', done));
  ctx.body.append(box); get();
} });

// ---- Schedule ----
const WHEN = [['0 3 * * *', 'Every day at 3:00'], ['0 * * * *', 'Every hour'], ['*/15 * * * *', 'Every 15 minutes'], ['0 4 * * 0', 'Every Sunday at 4:00'], ['0 5 1 * *', 'First day of the month at 5:00'], ['@reboot', 'When the server starts']];
const DAY = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
/** A cron time for people: what goes on the board, and how often it happens. */
export function said(t) {
  if (t === '@reboot') return ['Start', 'Each time the server starts'];
  const [m, hr, d, mon, w, more] = ({ '@hourly': '0 * * * *', '@daily': '0 0 * * *', '@midnight': '0 0 * * *', '@weekly': '0 0 * * 0', '@monthly': '0 0 1 * *', '@yearly': '0 0 1 1 *', '@annually': '0 0 1 1 *' }[t] || t).split(/\s+/);
  const is = (x) => /^\d+$/.test(x || ''), step = (x) => /^\*\/(\d+)$/.exec(x || '')?.[1], odd = ['Own', t];
  if (!w || more || mon !== '*' && !(is(mon) && is(d))) return odd;
  if (d === '*' && w === '*' && hr === '*') return step(m) ? [`${step(m)} min`, `Every ${step(m)} minutes`] : m === '*' ? ['1 min', 'Every minute'] : is(m) ? ['1 h', m === '0' ? 'Every hour' : `Every hour, ${m} minutes past`] : odd;
  if (d === '*' && w === '*' && step(hr) && is(m)) return [`${step(hr)} h`, `Every ${step(hr)} hours`];
  if (!is(m) || !is(hr) || +hr > 23 || +m > 59) return odd;
  const at = clockTime(+hr, +m), days = w.split(',');
  if (mon !== '*') return [at, `Every year on ${new Date(2024, +mon - 1, +d).toLocaleDateString([], { day: 'numeric', month: 'long' })}`];
  if (d !== '*') return is(d) && w === '*' ? [at, `Day ${d} of every month`] : odd;
  return w === '*' ? [at, 'Every day'] : w === '1-5' ? [at, 'Monday to Friday'] : days.every(is) ? [at, days.length === 1 ? `Every ${DAY[+w % 7]}` : days.map((x) => DAY[+x % 7]).join(', ')] : odd;
}
register({ id: 'schedule', name: 'Schedule', icon: 'clock', w: 760, h: 540, words: 'cron tasks automatic timer', render(ctx) {
  const box = col(); let lines = [], was;
  const RE = /^(#off )?(@\w+|(?:\S+\s+){4}\S+)\s+(.+)$/;
  const put = async (l) => { try { await api('cron', { method: 'PUT', body: { text: l.join('\n'), was } }); toast('Schedule saved'); } finally { get(); } };
  function edit(i) {
    const from = lines[i], m = i == null ? null : from.match(RE), cmd = h('input', { class: 'mono', required: true, value: m?.[3] || '', placeholder: `/home/${S.info.user || 'ubuntu'}/backup.sh`, spellcheck: false, autocapitalize: 'off' });
    const words = h('small', {}), tell = () => { const [a, b] = said(time.value.trim()); words.textContent = b === time.value.trim() ? 'Minute, hour, day, month, weekday, in the server\'s time zone' : `${b}${/\d:/.test(a) ? ` at ${a}` : ''}, in the server's time zone`; };
    const time = h('input', { class: 'mono', required: true, value: m?.[2] || WHEN[0][0], oninput: () => tell() }), pick = h('select', { 'aria-label': 'When', onchange: () => { if (pick.value) time.value = pick.value; tell(); } }, WHEN.map(([v, l]) => h('option', { value: v }, l)), h('option', { value: '' }, 'Custom'));
    pick.value = WHEN.some((w) => w[0] === time.value) ? time.value : ''; tell();
    dialog({ title: m ? 'Edit task' : 'New task', body: [field('Command', cmd), field('When', pick), h('label', { class: 'field' }, h('span', {}, 'Cron time'), time, words)], actions: [{ label: 'Save', main: true, run: () => { const n = `${m?.[1] || ''}${time.value.trim()} ${cmd.value.trim()}`; if (!RE.test(n)) throw new Error('The time needs five parts, such as 0 3 * * *'); const l = [...lines], at = l.indexOf(from); if (m && at < 0) throw new Error('This task was changed somewhere else. Close this and look again'); if (m) l[at] = n; else l.push(n); return put(l); } }] });
  }
  const get = () => load(box, () => api('cron'), (r) => {
    was = r.text; lines = r.text.replace(/\n+$/, '').split('\n').filter((l, i, a) => l || a.length > 1);
    const jobs = lines.map((l, i) => [l.match(RE), i]).filter(([m, i]) => m && (m[1] || !lines[i].startsWith('#'))), on = jobs.filter(([m]) => !m[1]).length;
    if (!jobs.length) return empty('schedule', 'Nothing is scheduled', 'Run backups, clean-ups or your own scripts at set times, without being there.', btn('New task', () => edit(), { icon: 'plus', kind: 'primary' }));
    return h('div', { class: 'pad stack' }, say(on === 1 ? 'One task runs by itself' : `${on || 'No'} tasks run by themselves`, `They run as ${S.info.user || 'your user'}, in the server's own time.`, btn('New task', () => edit(), { icon: 'plus', kind: 'primary' })),
      h('div', { class: 'board1 card1' }, jobs.map(([m, i]) => { const [at, often] = said(m[2]); return h('div', { class: `line ${m[1] ? 'off' : ''}` }, h('span', { class: 'at num' }, at), h('button', { type: 'button', class: 'grow plain-btn', onclick: () => edit(i) }, h('div', { class: 'mono cut' }, m[3]), h('p', {}, m[1] ? `${often}, switched off` : often)),
        h('input', { type: 'checkbox', checked: !m[1], 'aria-label': `Run ${m[3]}`, onchange: () => { const l = [...lines]; l[i] = m[1] ? l[i].slice(5) : `#off ${l[i]}`; put(l).catch(oops); } }), ib('trash-2', 'Delete task', () => { const from = lines[i]; confirm('Delete this task?', m[3], 'Delete', () => { const at = lines.indexOf(from); return put(lines.filter((_, x) => x !== at)); }); })); })));
  });
  ctx.body.append(box); get();
} });

// ---- Other servers ----
register({ id: 'servers', name: 'Servers', icon: 'server', w: 860, h: 600, words: 'ssh remote fleet hosts monitor', render(ctx) {
  const box = col(); let hosts = [], fleet = [], one = ctx.payload?.id || null;
  function add() {
    const f = { name: h('input', { required: true, maxlength: 60 }), host: h('input', { required: true, autocapitalize: 'off', spellcheck: false, placeholder: '203.0.113.10' }), user: h('input', { required: true, value: 'ubuntu', autocapitalize: 'off', spellcheck: false }), port: h('input', { type: 'number', min: 1, max: 65535, value: '22', required: true }) };
    let auth = 'password', secret; const how = h('div'), out = h('p', { class: 'small under1', role: 'status' });
    const draw = () => { secret = auth === 'key' ? h('textarea', { class: 'mono', rows: 4, spellcheck: false, placeholder: '-----BEGIN OPENSSH PRIVATE KEY-----' }) : h('input', { type: 'password', autocomplete: 'off' }); fill(how, auth ? field(auth === 'key' ? 'Private key, without a passphrase' : 'Password', secret, 'Stored encrypted on this server') : h('p', { class: 'muted', style: { 'margin-bottom': '12px' } }, 'Uses the key shown on the Servers page. Add it to ~/.ssh/authorized_keys on that server first.')); };
    const body = (test) => ({ name: f.name.value.trim(), host: f.host.value.trim(), user: f.user.value.trim(), port: +f.port.value, auth, secret: auth ? secret.value : '', test });
    draw();
    dialog({ title: 'Add a server', body: [field('Name', f.name), field('Address', f.host), h('div', { class: 'pair', 'data-whole': '' }, field('User', f.user), field('SSH port', f.port)), h('div', { class: 'wrapseg', style: { 'margin-bottom': '12px' } }, seg([['password', 'Password'], ['key', 'Private key'], ['', 'This server\'s key']], auth, (v) => { auth = v; draw(); }, 'Sign in with')), how, h('div', { 'data-whole': '' }, btn('Test the connection', (e) => doing(e.currentTarget, async () => { out.className = 'small muted under1'; out.textContent = 'Connecting'; try { const r = await api('hosts', { body: body(true) }); out.className = 'small ok-t under1'; out.textContent = `Connected: ${r.system}`; } catch (x) { out.className = 'small danger-t under1'; out.textContent = x.message; } })), out)],
      actions: [{ label: 'Add', main: true, run: async () => { await api('hosts', { body: body(false) }); list(); } }] });
  }
  const acts = (s) => [ib('terminal', `Terminal on ${s.name}`, () => launch('terminal', { host: s.id, title: s.name })), ib('folder', `Files on ${s.name}`, () => launch('files', { host: s.id })), ib('trash-2', `Remove ${s.name}`, () => confirm(`Remove ${s.name}?`, 'Nothing changes on that server. Its saved password or key is deleted here.', 'Remove', async () => { await api(`hosts/${s.id}`, { method: 'DELETE' }); one = null; list(); }))];
  const state = (s) => {
    const n = s?.now; if (s?.down) return h('p', { class: 'off1 danger-t' }, s.error); if (!n) return h('p', { class: 'off1' }, 'Connecting');
    return [h('div', { class: 'instruments' }, [['Load', n.cpu], ['Memory', n.mem], ['Disk', n.disk]].map(([name, v]) => gauge({ name, v, sub: '' }))), h('div', { class: 'foot' }, spark((s.history || []).map((x) => x.cpu), '', 100), h('div', { class: 'num cut' }, `Up ${dur(n.uptime)}${s.rx != null ? `, ${bytes(s.rx)}/s in, ${bytes(s.tx)}/s out` : ''}`))];
  };
  const rack = (s, open) => h('section', { class: 'rack', 'data-whole': '' }, h('div', { class: 'top' }, h('span', { 'data-l': s.id }, lamp('')), h(open ? 'button' : 'div', { type: open ? 'button' : null, class: 'grow plain-btn', onclick: open ? () => { one = s.id; detail(); } : null }, h('b', { class: 'cut' }, s.name), h('div', { class: 'small cut' }, `${s.user}@${s.host}`)), acts(s)), h('div', { 'data-h': s.id }, h('p', { class: 'off1' }, 'Connecting')));
  const paint = () => fleet.forEach((s) => { const e = box.querySelector(`[data-h="${s.id}"]`), l = box.querySelector(`[data-l="${s.id}"]`); if (e) fill(e, state(s.state)); if (l) fill(l, lamp(s.state?.down ? 'bad' : s.state?.now ? 'on' : '')); });
  const poll = async () => { try { fleet = await api('fleet'); paint(); const down = fleet.filter((s) => s.state?.down).length, t = box.querySelector('.lead1 b'); if (t && !one) t.textContent = down ? `${down === 1 ? 'One server does' : `${down} servers do`} not answer` : `${hosts.length === 1 ? 'One more server' : `${hosts.length} more servers`}, all well`; } catch { /* next round */ } };
  const list = () => load(box, () => api('hosts'), (r) => {
    hosts = r.hosts; setTimeout(poll);
    return h('div', { class: 'pad stack' }, say(hosts.length ? `${hosts.length} more ${hosts.length === 1 ? 'server' : 'servers'}` : 'Your other servers', 'Read once a minute over SSH. You are told when one has a problem.', btn('Add a server', add, { icon: 'plus', kind: 'primary' })),
      hosts.length > 0 && h('div', { class: 'racks' }, hosts.map((s) => rack(s, true))),
      h('section', { class: 'card' }, h('h2', {}, 'This server\'s key'), h('p', { class: 'muted', style: { 'margin-bottom': '8px' } }, 'The safest way in: add this line to ~/.ssh/authorized_keys on the other server and no password is needed.'), r.key ? h('code', { class: 'mono pickall' }, r.key) : btn('Create a key', (e) => doing(e.currentTarget, async () => { await api('hosts/key', { method: 'POST' }); fill(box); list(); }))));
  });
  function detail() {
    const s = hosts.find((x) => x.id === one); if (!s) { one = null; return list(); }
    fill(box); let text = '';
    load(box, () => api(`hosts/${one}/detail`), (d) => {
      const svc = h('div', { class: 'cards two' }); const draw = () => fill(svc, d.services.filter((x) => x[0].includes(text) && (text || x[1] === 'failed' || x[2] === 'running')).slice(0, 80).map(([n, a, sub]) => h('div', { class: 'line' }, lamp(a === 'active' ? 'on' : a === 'failed' ? 'bad' : ''), h('span', { class: 'grow cut' }, n.replace('.service', '')), h('span', { class: a === 'failed' ? 'danger-t small' : 'muted small' }, a === 'failed' ? 'Failed' : sub === 'running' ? 'Running' : a === 'active' ? 'Finished' : 'Stopped'), ib('ellipsis', `Actions for ${n}`, (e) => menu(['restart', a === 'active' ? 'stop' : 'start'].map((x) => ({ label: x[0].toUpperCase() + x.slice(1), icon: { restart: 'rotate-cw', stop: 'square', start: 'play' }[x], run: async () => { try { await api(`hosts/${one}/detail`, { body: { name: n, action: x } }); toast(`${n}: done`); detail(); } catch (y) { oops(y); } } })), e.currentTarget)))));
      draw(); setTimeout(paint);
      return h('div', { class: 'pad stack' }, !isPhone() && h('div', {}, btn('All servers', () => { one = null; fill(box); list(); }, { icon: 'arrow-left' })), rack(s),
        h('section', { class: 'card' }, h('h2', {}, 'Busiest programs'), h('table', {}, h('thead', {}, h('tr', {}, ['Program', 'User', 'Processor', 'Memory'].map((t, i) => h('th', { class: i > 1 ? 'r' : '' }, t)))), h('tbody', {}, d.processes.map(([, u, c, m, n]) => h('tr', {}, h('td', {}, n), h('td', {}, u), h('td', { class: 'r' }, `${c}%`), h('td', { class: 'r' }, `${m}%`)))))),
        h('section', { class: 'card' }, h('h2', {}, 'Services'), h('input', { type: 'search', placeholder: 'Find any service', 'aria-label': 'Find a service', oninput: (e) => { text = e.target.value.toLowerCase(); draw(); } }), svc));
    });
  }
  ctx.back = () => { if (one) { one = null; fill(box); list(); return true; } };
  ctx.onpayload = (p) => { if (p.id) { one = p.id; detail(); } };
  ctx.body.append(box); api('hosts').then(async (r) => { hosts = r.hosts; if (one) { fleet = await api('fleet').catch(() => []); detail(); } else list(); }).catch(() => list()); ctx.every(15000, poll);
} });

// ---- Activity ----
const WORD = { running: ['Running', 'warn'], done: ['Done', 'ok'], failed: ['Failed', 'bad'], cancelled: ['Cancelled', ''] };
/** The log book: rows in their order, under the day they belong to. */
function book(l, at, row) {
  let day = ''; const today = new Date().toDateString(), before = new Date(Date.now() - 864e5).toDateString();
  return h('div', { class: 'book' }, l.flatMap((x) => { const d = new Date(at(x) * 1000), k = d.toDateString(), r = row(x, h('span', { class: 't num' }, d.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', hour12: !prefs.clock24 }))); if (k === day) return [r]; day = k; return [h('h3', {}, k === today ? 'Today' : k === before ? 'Yesterday' : d.toLocaleDateString([], { weekday: 'long', day: 'numeric', month: 'long' })), r]; }));
}
register({ id: 'activity', name: 'Activity', icon: 'history', w: 740, h: 540, words: 'tasks jobs history audit log', render(ctx) {
  let tab = 'tasks', job = ctx.payload?.job, next = 0, log, head, busy = false;
  const box = col(), top = h('div', { class: 'bar' });
  const bar = () => fill(top, job && !isPhone() && ib('arrow-left', 'All tasks', () => { job = null; show(); }), seg([['tasks', 'Tasks'], ['history', 'History']], tab, (v) => { tab = v; job = null; show(); }, 'Show'));
  const chip = (j) => h('span', { class: `chip ${WORD[j.status][1]}` }, WORD[j.status][0]);
  async function follow() {
    if (!job || busy) return; busy = true;
    try {
      const id = job, j = await api(`jobs/${id}?from=${next}`); if (id !== job) return;
      const end = log.scrollHeight - log.scrollTop - log.clientHeight < 60;
      if (j.lines.length) log.append(`${j.lines.join('\n')}\n`); next = j.next; if (end) log.scrollTop = 1e9;
      const k = j.status + j.ended; if (head.dataset.k !== k) { head.dataset.k = k; fill(head, h('h2', { class: 'grow' }, j.title), chip(j), j.status === 'running' && btn('Cancel', (e) => doing(e.currentTarget, () => api(`jobs/${id}`, { method: 'DELETE' })))); }
    } catch (e) { if (e.status === 404) { job = null; show(); } } finally { busy = false; }
  }
  function show() {
    bar(); fill(box);
    if (job) { next = 0; log = h('pre', { class: 'log', tabindex: 0, 'aria-label': 'Task output' }); head = h('div', { class: 'bar' }); fill(box, head, log); follow(); return; }
    if (tab === 'tasks') load(box, () => api('jobs'), (l) => (l.length ? book(l, (j) => j.started, (j, t) => h('button', { type: 'button', class: 'row plain-btn', onclick: () => { job = j.id; show(); } }, t, h('div', { class: 'grow' }, h('div', { class: 'name1' }, j.title), j.last && h('div', { class: 'muted small cut' }, j.last)), chip(j))) : empty('activity', 'No tasks yet', 'Installs, updates and backups write their progress here.')));
    else load(box, () => api('activity'), (l) => (l.length ? book(l, (a) => a.t, (a, t) => h('div', { class: 'row' }, t, h('div', { class: 'grow' }, h('div', { class: 'cut' }, a.detail || a.action), h('div', { class: 'muted small' }, a.action.replace(/-/g, ' '), a.who && `, by ${a.who}`)))) : empty('activity', 'A clean book', 'Every change made through PraxelOS is written down here.')));
  }
  ctx.back = () => { if (job && tab === 'tasks') { job = null; show(); return true; } };
  ctx.onpayload = (p) => { if (p.job) { job = p.job; tab = 'tasks'; show(); } };
  ctx.body.append(top, box); show();
  ctx.every(1000, () => { if (job) follow(); });
} });
