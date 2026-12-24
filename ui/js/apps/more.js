// Backups, People, Domains and Projects.
import { h, fill, icon, api, q, btn, ib, bytes, ago, agoLong, when, load, confirm, oops, empty, dialog, field, note, menu, isPhone } from '../core.js';
import { register, S, jobStarted } from '../shell.js';
import { INKS, onto } from '../art.js';
import { placeName } from '../faces.js';
import { say, clockTime } from './system.js';
import { download } from './files.js';
import { keepKey } from './start.js';

const page = (ctx) => { const box = h('div', { class: 'scroll' }); ctx.body.append(box); return box; };
const line = (a, b, ...acts) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'cut' }, a), b && h('p', { class: 'wrap1' }, b)), acts);
const card = (t, ...k) => h('section', { class: 'card' }, h('h2', {}, t), k);
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

// ---- Backups ----
register({ id: 'backups', name: 'Backups', icon: 'archive', w: 800, h: 620, words: 'restore schedule database copy retention', render(ctx) {
  const box = page(ctx); let data;
  const kinds = { app: 'App', database: 'Database', folder: 'Folder', settings: 'PraxelOS settings' };
  const nameOf = (k, t) => (k === 'app' ? S.apps.find((a) => a.id === t)?.name || t : k === 'settings' ? 'PraxelOS settings' : t);
  const picker = () => {
    const what = h('select', {}, S.apps.map((a) => h('option', { value: `app:${a.id}` }, `App: ${a.name}`)), data.databases.filter((d) => d.running).map((d) => h('option', { value: `database:${d.name}` }, `Database: ${d.name}`)), h('option', { value: 'settings:' }, 'PraxelOS settings'), h('option', { value: 'folder:' }, 'A folder'));
    const path = h('input', { placeholder: '/srv/photos', 'aria-label': 'Folder', spellcheck: false, autocapitalize: 'off' }), wrap = h('div', { hidden: true }, field('Folder', path));
    what.onchange = () => { wrap.hidden = what.value !== 'folder:'; };
    return { ui: [field('What', what), wrap], get: () => { const [kind, ...t] = what.value.split(':'); return { kind, target: kind === 'folder' ? path.value.trim() : t.join(':') }; } };
  };
  const now = () => { const p = picker(); dialog({ title: 'Back up now', body: p.ui, actions: [{ label: 'Back up', main: true, run: async () => { jobStarted(await api('backups', { body: { action: 'backup', ...p.get() } }), true); } }] }); };
  const plan = () => {
    const p = picker(), day = h('select', {}, h('option', { value: '' }, 'Every day'), DAYS.map((d, i) => h('option', { value: String(i) }, `Every ${d}`))), at = h('select', {}, Array.from({ length: 24 }, (_, i) => h('option', { value: String(i), selected: i === 3 }, clockTime(i)))), keep = h('input', { type: 'number', min: 1, max: 365, value: '7', required: true });
    dialog({ title: 'Schedule a backup', body: [p.ui, field('How often', day), field('At about', at, 'In your server\'s time zone. An app pauses for a moment while it is copied.'), field('Copies to keep', keep, 'Older scheduled copies are deleted. Ones you make yourself always stay.')], actions: [{ label: 'Schedule', main: true, run: async () => { await api('backups', { method: 'PUT', body: { ...p.get(), day: day.value === '' ? null : +day.value, hour: +at.value, keep: +keep.value } }); get(); } }] });
  };
  const restore = (kind, target, c) => {
    if (kind === 'app') return confirm(`Restore ${nameOf(kind, target)}?`, `Its data goes back to ${when(c.when)}. Everything newer is replaced.`, 'Restore', async () => { jobStarted(await api(`apps/${target}`, { body: { action: 'restore', file: c.file } }), true); });
    confirm(`Restore the database in ${target}?`, `It goes back to ${when(c.when)}. Everything newer is replaced.`, 'Restore', async () => { jobStarted(await api('backups', { body: { action: 'restore', kind, target, file: c.file } }), true); });
  };
  const split = (place) => { const m = place.match(/^_(database|folder|settings)-?(.*)$/); return m ? [m[1], m[2]] : ['app', place]; };
  const day = (t) => new Date(t * 1000).toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' });
  const copy = (kind, target, c) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'date1 num cut' }, day(c.when)), h('p', { class: 'num' }, `${clockTime(new Date(c.when * 1000).getHours(), new Date(c.when * 1000).getMinutes())}, ${bytes(c.size)}`)), h('span', { class: `stamp hide-s ${c.auto ? 'info' : 'bad'}` }, c.auto ? 'By schedule' : 'By hand'),
    (kind === 'app' || kind === 'database') && btn('Restore', () => restore(kind, target, c)), ib('download', 'Download', () => download(c.path)), ib('trash-2', 'Delete this copy', () => confirm('Delete this copy?', 'This cannot be undone.', 'Delete', async () => { await api('backups', { body: { action: 'delete', kind, target, file: c.file } }); get(); })));
  const get = () => load(box, async () => { data = await api('backups'); return data; }, (d) => {
    const newest = Math.max(0, ...d.places.flatMap((p) => p.copies.map((c) => c.when))), n = d.plans.length;
    if (!n && !d.places.length) return empty('backups', 'The safe is empty', 'Schedule a backup and PraxelOS makes a copy while you sleep.', btn('Schedule', plan, { icon: 'clock', kind: 'primary' }), btn('Back up now', now, { icon: 'archive' }), S.info.key && btn('Download the key', () => keepKey(S.info.key), { icon: 'download' }));
    return h('div', { class: 'pad stack' }, say(newest ? `Last copy ${agoLong(newest)}` : 'No copy yet', `${n ? `${n === 1 ? 'One thing copies itself' : `${n} things copy themselves`}. ` : ''}Copies stay on this server, so download important ones too.`, btn('Back up now', now, { icon: 'archive' }), btn('Schedule', plan, { icon: 'clock', kind: 'primary' })),
      n > 0 && card('On a schedule', h('div', { class: 'cards two' }, d.plans.map((p) => line(p.kind === 'settings' ? kinds.settings : nameOf(p.kind, p.target), `${p.kind === 'database' ? 'Database, ' : ''}${p.day == null ? 'every day' : `every ${DAYS[p.day]}`} at ${clockTime(p.hour)}, keeps ${p.keep}`.replace(/^e/, 'E'), ib('x', 'Stop this schedule', () => confirm('Stop this schedule?', 'The copies already made stay.', 'Stop', async () => { await api(`backups/${p.id}`, { method: 'DELETE' }); get(); })))))),
      d.places.map((p) => { const [kind, target] = split(p.place); return card(placeName(p.place), p.copies.slice(0, 30).map((c) => copy(kind, target, c))); }),
      S.info.key && h('div', { class: 'note keep1' }, icon('info'), h('div', { class: 'grow' }, `A copy of the PraxelOS settings leaves out ${S.info.key}. Without that file the passwords stored in them cannot be opened, so keep one somewhere else.`), btn('Download the key', () => keepKey(S.info.key))));
  });
  ctx.onpayload = (p) => { if (p.plan && data) plan(); };
  get().then(() => { if (ctx.payload?.plan && data) plan(); }); document.addEventListener('job-end', get); ctx.onClose(() => document.removeEventListener('job-end', get));
} });

// ---- People and keys ----
const FACE = ['marigold', 'sea', 'brick', 'pine', 'clay', 'moss', 'sky'];
const face = (name) => { const c = INKS[FACE[[...name].reduce((v, x) => v + x.charCodeAt(0), 0) % FACE.length]][0]; return h('span', { class: 'face', style: { '--c': c, '--on-c': onto(c) }, 'aria-hidden': 'true' }, name[0]); };
register({ id: 'people', name: 'People and keys', icon: 'users', w: 740, h: 580, words: 'users accounts ssh keys sudo admin', render(ctx) {
  const box = page(ctx);
  const key = () => h('textarea', { class: 'mono', rows: 4, required: true, spellcheck: false, placeholder: 'ssh-ed25519 AAAA... you@laptop' });
  const act = async (name, action) => { try { await api('users', { body: { name, action } }); get(); } catch (e) { oops(e); } };
  const addPerson = () => { const n = h('input', { required: true, pattern: '[a-z][a-z0-9_\\-]*', maxlength: 32, autocapitalize: 'off', spellcheck: false }), t = key(); dialog({ title: 'Add a person', body: [field('Name', n, 'Lowercase letters and numbers'), field('Their public SSH key', t, 'They run ssh-keygen and send you the .pub file')], actions: [{ label: 'Add', main: true, run: async () => { await api('users', { body: { action: 'add', name: n.value.trim(), key: t.value } }); get(); } }] }); };
  const addKey = () => { const t = key(); dialog({ title: 'Add a key', body: field('Public key', t, 'The .pub file, never the private one'), actions: [{ label: 'Add', main: true, run: async () => { await api('keys', { body: { add: t.value } }); get(); } }] }); };
  const get = () => load(box, () => Promise.all([api('users'), api('keys')]), ([users, k]) => h('div', { class: 'pad stack' },
    h('section', { class: 'stack' }, say(`${users.length} ${users.length === 1 ? 'person' : 'people'} on this server`, 'Each signs in over SSH with a key of their own. This does not let them into PraxelOS.', btn('Add a person', addPerson, { icon: 'plus' })),
      h('div', { class: 'cards two' }, users.map((u) => h('div', { class: 'line' }, face(u.name), h('div', { class: 'grow' }, h('div', { class: 'name1' }, u.name), h('p', { class: 'wrap1' }, [u.me ? 'PraxelOS runs as this account' : u.blocked ? 'Cannot sign in' : u.admin ? 'Can change anything (sudo)' : 'Ordinary account', u.home].join(', '))), !u.me && ib('ellipsis', `Actions for ${u.name}`, (e) => menu([
        u.admin ? { label: 'Take away sudo', icon: 'minus', run: () => act(u.name, 'not-admin') } : { label: 'Allow sudo', icon: 'shield', run: () => confirm(`Let ${u.name} use sudo?`, 'They can then change anything on this server.', 'Allow', () => act(u.name, 'admin')) },
        u.blocked ? { label: 'Allow sign-in again', icon: 'check', run: () => act(u.name, 'unblock') } : { label: 'Block sign-in', icon: 'lock', run: () => act(u.name, 'block') }, null,
        { label: 'Remove', icon: 'trash-2', danger: true, run: () => confirm(`Remove ${u.name}?`, `The account goes away. The files in ${u.home} stay.`, 'Remove', async () => { await api('users', { body: { name: u.name, action: 'remove' } }); get(); }) }], e.currentTarget)))))),
    h('section', { class: 'stack' }, say(`${k.keys.length} ${k.keys.length === 1 ? 'key opens' : 'keys open'} ${k.user}`, 'Any computer with one of these can sign in to this server.', btn('Add a key', addKey, { icon: 'plus' })),
      h('div', { class: 'keytags' }, k.keys.map((x) => h('div', { class: 'keytag', 'data-whole': '' }, h('div', { class: 'grow' }, h('div', { class: 'name1' }, x.name || 'No name'), h('div', { class: 'mono small cut', title: x.print }, x.print)), ib('trash-2', `Remove ${x.name || 'key'}`, () => confirm(`Remove ${x.name || 'this key'}?`, 'That computer can no longer sign in. Make sure you still have another way in.', 'Remove', async () => { await api('keys', { body: { remove: x.print } }); get(); }))))))));
  get();
} });

// ---- Domains ----
register({ id: 'domains', name: 'Domains', icon: 'globe', w: 820, h: 620, words: 'dns cloudflare certificate https ssl', render(ctx) {
  const box = page(ctx), TYPES = ['A', 'AAAA', 'CNAME', 'TXT', 'MX', 'NS']; let zone = null;
  const token = () => { const t = h('input', { type: 'password', autocomplete: 'off', required: true, autofocus: true }); dialog({ title: 'Connect Cloudflare', body: [field('API token', t, 'At dash.cloudflare.com, open your profile, Settings, API credentials, API tokens, and use the "Edit zone DNS" template. It is stored encrypted on your server.')], actions: [{ label: 'Connect', main: true, run: async () => { await api('domains', { body: { token: t.value } }); get(); } }] }); };
  const edit = (r = {}) => {
    const kind = h('select', { disabled: !!r.id }, TYPES.map((t) => h('option', { value: t, selected: t === r.type }, t))), name = h('input', { value: r.name || '', required: true, placeholder: `app.${zone.name}`, spellcheck: false, autocapitalize: 'off' }), to = h('input', { value: r.content || (r.id ? '' : S.info.public_ip || ''), required: true, spellcheck: false, autocapitalize: 'off' }), px = h('input', { type: 'checkbox', checked: r.id ? r.proxied : true });
    dialog({ title: r.id ? 'Change record' : 'New record', body: [field('Type', kind, 'A points a name at an IPv4 address'), field('Name', name), field('Points to', to), h('label', { class: 'line' }, h('div', { class: 'grow' }, 'Through Cloudflare', h('p', {}, 'Hides your server\'s address')), px)], actions: [{ label: 'Save', main: true, run: async () => { await api(`domains/${zone.id}`, { body: { id: r.id || '', type: r.type || kind.value, name: name.value, content: to.value, proxied: px.checked } }); records(); } }] });
  };
  const back = () => { zone = null; fill(box); get(); };
  const records = () => { fill(box); load(box, () => api(`domains/${zone.id}`), (l) => h('div', { class: 'pad stack' }, !isPhone() && h('div', {}, btn('All domains', back, { icon: 'arrow-left' })),
    say(zone.name, `${l.length || 'No'} ${l.length === 1 ? 'record says' : 'records say'} where this name leads.`, btn('New record', () => edit(), { icon: 'plus', kind: 'primary' })),
    l.length > 0 && h('div', { class: 'card' }, l.map((r) => h('div', { class: 'line' }, h('span', { class: 'tag', style: { width: '64px', 'text-align': 'center' } }, r.type), h('div', { class: 'grow' }, h('div', { class: 'name1' }, r.name), h('p', { class: 'wrap1' }, `${r.content}${r.proxied ? ', through Cloudflare' : ''}`)), TYPES.includes(r.type) && ib('pencil', `Change ${r.name}`, () => edit(r)), ib('trash-2', `Delete ${r.name}`, () => confirm(`Delete ${r.type} ${r.name}?`, 'Whatever uses this name stops working once the change spreads.', 'Delete', async () => { await api(`domains/${zone.id}/${r.id}`, { method: 'DELETE' }); records(); }))))))); };
  ctx.back = () => { if (zone) { back(); return true; } };
  const watch = () => { const i = h('input', { required: true, placeholder: 'www.example.com', spellcheck: false, autocapitalize: 'off', autofocus: true }); dialog({ title: 'Watch a certificate', body: field('Address', i, 'Checked twice a day. You are told two weeks before it ends.'), actions: [{ label: 'Watch', main: true, run: async () => { await api('certs', { body: { host: i.value } }); get(); } }] }); };
  const drop = () => confirm('Disconnect Cloudflare?', 'Your domains keep working. The token is deleted from this server.', 'Disconnect', async () => { await api('domains', { body: { token: '' } }); get(); });
  const cert = (c) => { const days = c.until && Math.floor((c.until - Date.now() / 1000) / 86400), bad = !c.until || !c.trusted; return h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', { class: 'name1' }, c.host), h('p', { class: 'wrap1' }, bad ? c.why : `Until ${new Date(c.until * 1000).toLocaleDateString([], { day: 'numeric', month: 'long', year: 'numeric' })}, by ${c.issuer}`)), h('span', { class: `stamp ${bad ? 'bad' : days < 14 ? 'warn' : 'ok'}` }, c.until ? `${days} days` : 'None'), ib('x', `Stop watching ${c.host}`, async () => { await api(`certs?${q({ host: c.host })}`, { method: 'DELETE' }).catch(oops); get(); })); };
  const get = () => load(box, () => api('domains'), (d) => h('div', { class: 'pad stack' },
    h('section', { class: 'stack' }, d.ready ? say(d.zones.length === 1 ? 'One name leads here' : `${d.zones.length} names lead here`, 'Your domains at Cloudflare. Open one to change where it points.', btn('Disconnect', drop)) : say('Where do your names point?', 'Connect Cloudflare and change that here, without leaving your server.', btn('Connect Cloudflare', token, { kind: 'primary', icon: 'cloud' })), d.error && note(d.error, 'bad'),
      d.ready && h('div', { class: 'signs' }, d.zones.map((z) => h('button', { type: 'button', onclick: () => { zone = z; records(); } }, z.name, h('small', {}, z.status === 'active' ? 'Active' : z.status === 'pending' ? 'Waiting for its name servers' : z.status))))),
    card('Certificates', d.certs.length === 0 && h('p', { class: 'muted' }, 'Watch your https addresses, so a certificate never runs out unnoticed.'), d.certs.map(cert), h('div', { class: 'under1' }, btn('Watch an address', watch, { icon: 'plus' })))));
  get();
} });

// ---- Projects ----
register({ id: 'projects', name: 'Projects', icon: 'rocket', w: 820, h: 620, words: 'deploy git staging release rollback', render(ctx) {
  const box = page(ctx);
  async function edit(p) {
    const full = p ? await api(`projects/${p.id}`).catch((e) => { oops(e); }) : { project: {}, env: '' }; if (!full) return;
    const v = full.project, i = (val, o = {}) => h('input', { value: String(val ?? ''), required: true, spellcheck: false, autocapitalize: 'off', ...o }), num = (n) => i(n, { type: 'number', min: 1, max: 65535 });
    const f = { name: i(v.name), repo: i(v.repo, { placeholder: 'https://github.com/you/project.git' }), branch: i(v.branch || 'main'), inner: num(v.inner || 3000), live_port: num(v.live_port || 8100), staging_port: num(v.staging_port || 8101) }, env = h('textarea', { class: 'mono', rows: 4, spellcheck: false, value: full.env, placeholder: 'DATABASE_URL=...' });
    dialog({ title: p ? `Settings of ${v.name}` : 'Add a project', wide: true, body: [h('div', { class: 'pair', 'data-whole': '' }, field('Name', f.name), field('Branch', f.branch)), field('Git address', f.repo, 'The project needs a Dockerfile. For a private one, use its git@ address and add this server\'s key (Servers app) as a deploy key.'), field('Port inside', f.inner, 'The port your program listens on'), h('div', { class: 'pair', 'data-whole': '' }, field('Port for staging', f.staging_port), field('Port for live', f.live_port)), field('Settings', env, 'One NAME=value on each line, stored encrypted. Files your program saves in /data are kept between versions, but are not in Backups.')], actions: [{ label: 'Save', main: true, run: async () => { await api('projects', { body: { id: v.id || '', ...Object.fromEntries(Object.entries(f).map(([k, e]) => [k, e.type === 'number' ? +e.value : e.value.trim()])), env: env.value } }); get(); } }] });
  }
  const run = async (p, action, tag) => { try { jobStarted(await api(`projects/${p.id}`, { body: { action, tag } }), true); } catch (e) { oops(e); } };
  const bay = (p, live) => {
    const [tag, state, port] = live ? [p.live, p.live_state, p.live_port] : [p.staging, p.staging_state, p.staging_port], v = p.versions.find((x) => x.tag === tag), up = state === 'running';
    return h('div', { class: `bay ${live ? 'live' : ''}`, 'data-whole': '' }, h('div', {}, h('h3', {}, live ? 'Live' : 'Staging'), h('p', { class: 'wrap1' }, v ? v.commit || v.tag : live ? 'Nothing is released yet' : 'Build a version to try it here'), v && h('p', { class: 'muted small' }, ago(v.when))),
      h('div', { class: 'foot' }, v ? h('span', { class: `chip ${up ? 'ok' : 'bad'}` }, up ? `Port ${port}` : 'Stopped') : h('span'), live ? p.versions.length > 1 && btn('Go back', (e) => menu(p.versions.filter((x) => x.tag !== p.live).map((x) => ({ label: `${x.commit || x.tag} (${ago(x.when)})`, icon: 'undo-2', run: () => run(p, 'rollback', x.tag) })), e.currentTarget), { kind: 'plain', icon: 'undo-2' }) : btn('Build', () => run(p, 'staging'), { icon: 'package' })));
  };
  const get = () => load(box, () => api('projects'), (l) => (l.length ? h('div', { class: 'pad stack' }, say(l.length === 1 ? 'One project' : `${l.length} projects`, 'Build a version for staging, look at it there, then release it to everyone.', btn('Add a project', () => edit(), { icon: 'plus' })),
    l.map((p) => h('section', { class: 'card' }, h('div', { 'data-whole': '', style: { display: 'flex', gap: '4px', 'align-items': 'center', 'margin-bottom': '10px' } }, h('div', { class: 'grow' }, h('h2', { class: 'cut' }, p.name), h('div', { class: 'muted small cut' }, `${p.repo}, ${p.branch}`)), ib('settings', `Settings of ${p.name}`, () => edit(p)), ib('trash-2', `Remove ${p.name}`, () => confirm(`Remove ${p.name}?`, 'Both versions stop. Its stored files stay in Docker until you delete them there.', 'Remove', () => run(p, 'remove')))),
      h('div', { class: 'bays' }, bay(p, false), btn('Release', () => run(p, 'release'), { icon: 'rocket', kind: 'primary', disabled: !p.staging || p.staging === p.live }), bay(p, true)))))
    : empty('projects', 'No projects yet', 'Bring your own code from Git. If a new version does not answer, the old one comes back by itself.', btn('Add a project', () => edit(), { kind: 'primary' }))));
  get(); document.addEventListener('job-end', get); ctx.onClose(() => document.removeEventListener('job-end', get));
} });
