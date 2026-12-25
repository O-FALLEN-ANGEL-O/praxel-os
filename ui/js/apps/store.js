// The App Store: a printed catalogue, your own apps, and add-ons.
import { h, fill, tile, api, btn, ib, bytes, ago, when, seg, load, doing, confirm, toast, oops, empty, dialog, field, note, menu, loading, isPhone } from '../core.js';
import { register, launch, S, facts, project, refreshApps, jobStarted, appUrl, refreshAddons } from '../shell.js';
import { prefs, save } from '../prefs.js';
import { iconPicker, lookOf } from '../look.js';
import { say } from './system.js';
import { download } from './files.js';
import { progress, filling } from '../motion.js';

const STATE = { running: ['Running', 'ok'], stopped: ['Stopped', ''], partial: ['Partly running', 'warn'], missing: ['Not started', 'warn'], unknown: ['Unknown', ''] };
const chip = (a) => { const p = progress(a.id); return p ? h('span', { class: `chip ${p.bad ? 'bad' : 'warn'}` }, p.short) : a.job ? h('span', { class: 'chip warn' }, 'Working') : h('span', { class: `chip ${STATE[a.state][1]}` }, STATE[a.state][0]); };
/** An install as it goes on, in the steps docker names. It is read aloud when another part of the work begins, not for each step. */
function coming(id) {
  const i = h('i'), t = h('div', { class: 'track', role: 'progressbar', 'aria-label': 'Installing', 'aria-valuemin': 0 }, i), words = h('p', {}), said = h('span', { class: 'sr', role: 'status' });
  const e = h('div', { class: 'card stack coming1', 'data-whole': '' }, words, t, said), draw = () => {
    const p = progress(id); if (!p || p.bad) return; if (words.textContent !== p.words) words.textContent = p.words; const part = p.words.split(',')[0]; if (said.textContent !== part) said.textContent = part;
    i.style.setProperty('--v', p.level); t.setAttribute('aria-valuemax', p.of); t.setAttribute('aria-valuenow', p.step); t.setAttribute('aria-valuetext', p.words);
  };
  e.draw = draw; draw(); return e;
}
export const reach = (b) => (b === '127.0.0.1' ? 'Only through a tunnel' : b === '0.0.0.0' ? 'All networks' : `Private network (${b})`);
/** Addresses Tailscale gives out: 100.64.0.0/10. */
const tail = () => (S.info.ips || []).find((i) => { const [a, b] = i.split('.').map(Number); return a === 100 && b > 63 && b < 128; });
const fact = (k, v) => h('div', {}, h('span', { class: 'muted' }, k), h('b', {}, v));
const need = (i) => i.ram_mb > 0 && bytes(i.ram_mb * 1048576).replace('.0 ', ' ');
/** The icon an app has on the desktop, with what the owner changed about it. */
const mine_ = (a) => ({ id: a.id, name: a.name, icon: a.icon, colors: a.colors, docker: a, ...prefs.look[`app-${a.id}`] });

register({ id: 'store', name: 'App Store', icon: 'store', w: 980, h: 660, words: 'install apps docker manage backup', render(ctx) {
  let tab = 'discover', cat = 'All', text = '', items = [], inside = false;
  const box = h('div', { class: 'scroll col', style: { overflow: 'hidden' } });
  const search = h('input', { type: 'search', placeholder: 'Search the store', 'aria-label': 'Search the store', oninput: (e) => { text = e.target.value.toLowerCase(); if (tab !== 'discover') pick('discover'); else discover(); } });
  const top = h('div', { class: 'bar' });
  const bar = () => fill(top, inside && !isPhone() && ib('arrow-left', 'Back', () => pick(tab)), seg([['discover', 'Discover'], ['mine', `My apps${S.apps.length ? ` (${S.apps.length})` : ''}`], ['addons', 'Add-ons']], inside ? '' : tab, pick, 'Section'), h('span', { class: 'grow' }), !(inside && isPhone()) && [search, isPhone() ? ib('plus', 'Add your own', custom) : btn('Add your own', custom, { icon: 'plus' })]);
  ctx.back = () => { if (inside) { pick(tab); return true; } };
  function pick(t) { tab = t; inside = false; bar(); fill(box); if (t === 'mine') mine(); else if (t === 'addons') addons(); else getStore(); }
  const getStore = () => load(box, () => api('store'), (r) => { items = r; setTimeout(discover); return loading(); });

  /** One app a day gets the cover. It never shows what you have, or what this server cannot run. */
  const cover = () => { const l = items.filter((i) => !i.installed && i.fits), i = l[Math.floor(Date.now() / 864e5) % l.length]; return i && h('section', { class: 'cover1', 'data-whole': '' }, h('div', {}, h('h1', {}, i.name), h('p', {}, `${i.tagline}. ${need(i) ? `It wants about ${need(i)} of memory.` : ''}`), h('div', { class: 'under1' }, btn('Read more', () => detail(i), { kind: 'primary' }))), tile(i)); };
  const entry = (i) => h('button', { type: 'button', class: 'card sapp', onclick: () => detail(i) }, tile(i), h('div', { class: 'grow' }, h('h3', {}, i.name), h('p', {}, i.tagline), i.installed ? h('span', { class: 'chip ok' }, 'Installed') : i.kept && h('span', { class: 'chip' }, 'Data kept')));
  function discover() {
    if (inside) { inside = false; bar(); }
    const count = {}; items.forEach((i) => { count[i.category] = (count[i.category] || 0) + 1; });
    const cats = ['All', ...Object.keys(count).sort()], go = (c) => { cat = c; discover(); };
    const v = items.filter((i) => (cat === 'All' || i.category === cat || text) && `${i.name} ${i.tagline} ${i.category}`.toLowerCase().includes(text));
    const page = h('div', { class: 'scroll' }, h('div', { class: 'pad stack' }, S.dockerError && note(`Docker is not ready, so apps cannot be installed yet. ${S.dockerError}`, 'warn'),
      !text && h('select', { class: 'only-s', 'aria-label': 'Category', onchange: (e) => go(e.target.value) }, cats.map((c) => h('option', { value: c, selected: c === cat }, c === 'All' ? `All ${items.length} apps` : `${c} (${count[c]})`))),
      !text && cat === 'All' && cover(),
      v.length ? h('div', { class: 'cards' }, v.map(entry)) : empty('search', 'No app matches', 'You can still run almost anything: add it as your own app.', btn('Add your own', custom))));
    fill(box, h('div', { class: 'split' }, !text && h('nav', { class: 'side index', 'aria-label': 'Categories' }, cats.map((c) => h('button', { type: 'button', 'aria-current': String(c === cat), onclick: () => go(c) }, h('span', {}, c === 'All' ? 'All apps' : c), h('span', { class: 'num' }, String(count[c] || items.length))))), page));
  }
  function detail(i) {
    inside = true; shown = null; bar();
    const free = S.metrics && S.metrics.mem.total - S.metrics.mem.used, tight = i.ram_mb && free && i.ram_mb * 1048576 > free;
    fill(box, h('div', { class: 'pad stack' }, h('div', { class: 'hero' }, tile(i), h('div', { class: 'grow' }, h('h1', {}, i.name), h('p', { class: 'muted' }, i.tagline), h('div', { class: 'under1' }, i.installed ? btn('Manage', () => manage(i.id), { kind: 'primary' }) : btn(i.kept ? 'Install again' : 'Install', () => install(i), { kind: 'primary', disabled: !i.fits || !!S.dockerError })))),
      h('div', { class: 'facts' }, fact('Category', i.category), need(i) && fact('Memory, roughly', need(i)), fact('Runs on', i.arch.map((a) => (a === 'aarch64' ? 'Arm' : 'Intel and AMD')).join(', ')), i.site && fact('Website', h('a', { href: i.site, target: '_blank', rel: 'noopener noreferrer' }, new URL(i.site).hostname))),
      !i.fits && note('This app has no version for this server\'s processor.', 'bad'), tight && !i.installed && note(`This may be too much for your server: only ${bytes(free)} of memory is free.`, 'warn'), i.notes && note(i.notes), i.kept && note('Your data from last time is still here and will be used again.')));
  }
  let asked = false;
  async function install(i) {
    if (asked) return; asked = true;
    if (!tail()) await facts().catch(() => {}); // Tailscale may have come since this page was opened
    asked = false; const inputs = {}, ts = tail();
    const port = h('input', { type: 'number', min: 1024, max: 65535, value: String(i.port), required: true }), url = h('input', { type: 'url', placeholder: 'https://app.example.com' });
    const bind = h('select', {}, h('option', { value: '127.0.0.1' }, 'Only through a tunnel (safest)'), ts && h('option', { value: ts }, `My Tailscale devices (${ts})`), h('option', { value: '0.0.0.0' }, 'All networks'));
    const warn = h('div'); bind.onchange = () => fill(warn, bind.value === '0.0.0.0' && note('Docker opens this port past the server\'s own firewall. A firewall of your provider in front of it, such as Oracle Cloud\'s, still counts.', 'warn'));
    const extra = i.fields.map((f) => {
      const e = inputs[f.key] = f.kind === 'check' ? h('input', { type: 'checkbox', class: 'tick' }) : h('input', { type: f.kind === 'password' ? 'password' : 'text', value: f.kind === 'password' || i.kept ? '' : f.default, autocomplete: 'off', required: f.required && !i.kept, placeholder: i.kept ? 'Keep the one from last time' : f.generate ? 'Leave empty for a strong random one' : '' });
      return f.kind === 'check' ? h('label', { class: 'check1' }, e, f.label) : field(f.label, e, f.help);
    });
    dialog({ title: `Install ${i.name}`, body: [extra, i.port > 0 && [field('Port', port), field('Who can reach it', bind), warn, field('Web address, if you have one', url, 'The address you set up in Cloudflare or your proxy')]], actions: [{ label: 'Install', main: true, run: async () => {
      const values = Object.fromEntries(Object.entries(inputs).map(([k, e]) => [k, e.type === 'checkbox' ? String(e.checked) : e.value]));
      const r = await api('apps', { body: { id: i.id, port: i.port ? +port.value : 0, bind: bind.value, url: url.value.trim(), values } });
      await jobStarted(r); manage(i.id); // its page here shows how far it is, and so does its icon on the desktop
    } }] });
  }
  function custom() {
    const v = { icon: 'package' }, name = h('input', { required: true, maxlength: 40 }), port = h('input', { type: 'number', min: 1024, max: 65535, value: '9000' }), url = h('input', { type: 'url', placeholder: 'Optional' });
    const yaml = h('textarea', { class: 'mono', rows: 11, spellcheck: false, required: true, value: 'services:\n  app:\n    image: nginx:alpine\n    restart: unless-stopped\n    ports:\n      - "127.0.0.1:9000:80"\n' }), env = h('textarea', { class: 'mono', rows: 3, spellcheck: false, placeholder: "NAME='value'" });
    dialog({ title: 'Add your own app', wide: true, body: [field('Name', name), field('Docker Compose file', yaml, 'Paste the compose file from the app\'s documentation'), field('Settings (.env)', env), h('div', { class: 'pair', 'data-whole': '' }, field('Port its page uses', port), field('Web address', url)), h('h3', {}, 'Its icon'), iconPicker(v)], actions: [{ label: 'Install', main: true, run: async () => {
      const r = await api('apps/custom', { method: 'PUT', body: { name: name.value, compose: yaml.value, env: env.value, port: +port.value, url: url.value.trim(), icon: v.icon, colors: ['#E8CF9A', '#C2A25C'] } });
      const look = lookOf(v); if (r.id && (look.thing || look.sign || look.pic || look.pack || look.ink)) { prefs.look[`app-${r.id}`] = look; save(); }
      await jobStarted(r); pick('mine');
    } }] });
  }
  function addons() {
    const pickFolder = (title, body, go) => { const f = h('input', { value: body.folder || '~/Music', required: true, spellcheck: false, autocapitalize: 'off' }); dialog({ title, body: field('Folder it may read', f, 'It is made if it does not exist. The add-on sees nothing else.'), actions: [{ label: 'Install', main: true, run: () => go(f.value.trim()) }] }); };
    const put = async (body) => { const a = await api('plugins', { body }); await refreshAddons(); toast(`${a.name} is installed`); if (tab === 'addons') addons(); };
    const own = () => { const p = h('input', { required: true, placeholder: '~/my-addon', spellcheck: false, autocapitalize: 'off', autofocus: true }), f = h('input', { spellcheck: false, autocapitalize: 'off', placeholder: 'Only if it asks for files' }); dialog({ title: 'Install your own add-on', body: [field('Folder on this server', p, ['It holds plugin.json and index.html. ', project('') ? h('a', { href: project('blob/main/docs/plugins.md'), target: '_blank', rel: 'noopener' }, 'How to make one') : 'docs/plugins.md in the project shows how to make one.']), field('Folder it may read', f)], actions: [{ label: 'Install', main: true, run: () => put({ path: p.value.trim(), folder: f.value.trim() }) }] }); };
    const buttons = (a) => (a.installed ? [btn('Open', () => launch(`plugin-${a.id}`)), btn('Remove', () => confirm(`Remove ${a.name}?`, 'Your files stay.', 'Remove', async () => { await api(`plugins/${a.id}`, { method: 'DELETE' }); await refreshAddons(); addons(); }), { kind: 'plain' })] : btn('Install', () => (a.needs.includes('files') ? pickFolder(`Install ${a.name}`, a, (folder) => put({ id: a.id, folder })) : put({ id: a.id }).catch(oops)), { kind: 'primary' }));
    load(box, () => api('plugins'), (l) => h('div', { class: 'pad stack' }, say('Small apps that open right here', 'Each one is locked in a frame of its own and gets only what it asked for when you installed it.', btn('Install your own', own, { icon: 'puzzle' })),
      h('div', { class: 'cards wide' }, l.map((a) => h('div', { class: 'card sapp', 'data-whole': '' }, tile({ ...a, id: `plugin-${a.id}` }), h('div', { class: 'grow' }, h('h3', {}, a.name), h('p', {}, a.about), a.path && h('p', { class: 'small' }, a.path), h('div', { class: 'acts1 under1' }, buttons(a))))))));
  }
  function mine() {
    if (S.dockerError) return fill(box, empty('unplugged', 'Docker is not ready', S.dockerError, btn('Try again', async () => { await refreshApps(); mine(); }, { icon: 'refresh-cw' })));
    if (!S.apps.length) return fill(box, empty('box', 'No apps yet', 'Install one from the store and it appears here and on your desktop.', btn('Browse the store', () => pick('discover'), { kind: 'primary' })));
    fill(box, h('div', { class: 'pad' }, h('div', { class: 'cards two owned' }, S.apps.map((a) => filling(h('div', { class: 'line', 'data-comes': a.id }, tile(mine_(a), a.state === 'stopped'), h('button', { type: 'button', class: 'grow plain-btn', onclick: () => manage(a.id) }, h('div', { class: 'date1 cut' }, a.name), chip(a)), (a.port > 0 || a.url) && a.state === 'running' && btn('Open', () => launch(`app-${a.id}`)), ib('ellipsis', `Actions for ${a.name}`, (e) => actions(a, e.currentTarget))), a.id)))));
  }
  const run = async (a, action, extra) => { try { const r = await api(`apps/${a.id}`, { body: { action, ...extra } }), known = jobStarted(r); toast(`${a.name}: started`); await known; } catch (e) { oops(e); } };
  function actions(a, at) {
    menu([a.state !== 'running' && { label: 'Start', icon: 'play', run: () => run(a, 'start') }, a.state === 'running' && { label: 'Restart', icon: 'rotate-cw', run: () => run(a, 'restart') }, ['running', 'partial'].includes(a.state) && { label: 'Stop', icon: 'square', run: () => run(a, 'stop') }, { label: 'Update', icon: 'download', run: () => run(a, 'update') }, { label: 'Back up now', icon: 'archive', run: () => backup(a) }, { label: 'Manage', icon: 'settings', run: () => manage(a.id) }, null, { label: 'Uninstall', icon: 'trash-2', danger: true, run: () => uninstall(a) }], at);
  }
  const backup = (a) => confirm(`Back up ${a.name}?`, 'The app pauses while its data is copied, then starts again.', 'Back up', () => run(a, 'backup'), 'primary');
  function uninstall(a) {
    const wipe = h('input', { type: 'checkbox', class: 'tick' });
    dialog({ title: `Uninstall ${a.name}?`, body: h('div', { class: 'stack' }, h('p', { class: 'muted' }, 'Its data and backups are kept, so you can install it again later.'), h('label', { class: 'check1' }, wipe, 'Also delete its data. Only its backups stay.')), actions: [{ label: 'Uninstall', kind: 'danger', main: true, run: async () => { const r = await api(`apps/${a.id}`, { body: { action: wipe.checked ? 'erase' : 'uninstall' } }); jobStarted(r); pick('mine'); } }] });
  }
  let shown = null;
  /** One app, whether you have it or not. */
  async function see(id) { if (!items.length) try { items = await api('store'); } catch { /* the front page says what is wrong */ } const i = items.find((x) => x.id === id); if (!i) pick('discover'); else if (i.installed) manage(id); else detail(i); }
  /** Folders of yours that an app uses. They lie outside of it, so its copies leave them out. */
  const outside = ({ compose, env }) => {
    const set = Object.fromEntries([...env.matchAll(/^(\w+)=(['"]?)(.*)\2\s*$/gm)].map((m) => [m[1], m[3]])), at = [...compose.matchAll(/^\s*(?:-\s*["']?([~/$][^:"'\n]*):\/|(?:-\s*)?source:\s*["']?([~/$][^"'\s]*))/gm)].map((m) => (m[1] || m[2]).replace(/\$\{?(\w+)\}?/g, (_, k) => set[k] ?? ''));
    return [...new Set(at)].filter((p) => /^[~/]/.test(p) && !/^\/(var\/run|run|etc|proc|sys|dev)(\/|$)/.test(p));
  };
  function manage(id) {
    inside = true; tab = 'mine'; shown = id; bar(); fill(box);
    load(box, () => api(`apps/${id}`), (d) => {
      const m = d.app.manifest, a = S.apps.find((x) => x.id === id) || { id, name: m.name, icon: m.icon, colors: m.colors, state: 'unknown', port: d.app.port, bind: d.app.bind, url: d.app.url };
      const yaml = h('textarea', { class: 'mono', rows: 14, spellcheck: false, value: d.compose }), env = h('textarea', { class: 'mono', rows: Math.min(12, d.env.split('\n').length + 1), spellcheck: false, value: d.env, 'aria-label': 'Settings' }), url = h('input', { type: 'url', value: d.app.url, placeholder: 'https://app.example.com' });
      const log = h('pre', { class: 'log', style: { 'max-height': '320px' }, tabindex: 0 }, 'Loading');
      const getLog = () => api(`apps/${id}/logs`).then((r) => { log.textContent = r.text || 'Nothing logged yet'; log.scrollTop = 1e9; }, (e) => { log.textContent = e.message; });
      const sect = (t, open, ...k) => h('details', { class: 'card', open, ontoggle: t === 'Log' ? (e) => { if (e.target.open) getLog(); } : null }, h('summary', {}, t), h('div', { class: 'under1' }, k));
      const local = a.bind === '127.0.0.1' && !a.url && a.port > 0, up = a.state === 'running', away = outside(d), p = progress(id), log1 = (words) => btn(words, () => launch('activity', { job: p.job }), { icon: 'history' });
      return h('div', { class: 'pad stack' }, filling(h('div', { class: 'hero', 'data-comes': id }, tile(mine_(a)), h('div', { class: 'grow' }, h('h1', {}, a.name), h('span', { 'data-state': '' }, chip(a))), (a.port > 0 || a.url) && up && h('a', { class: 'btn primary', href: appUrl(a), target: '_blank', rel: 'noopener', style: { 'text-decoration': 'none' } }, 'Open')), id),
        p?.bad && note('It was not installed. The log says why.', 'bad'),
        p && !p.bad ? [coming(id), h('div', { class: 'acts1' }, log1('Show the log'))] : h('div', { class: 'acts1' }, !p && a.job && btn('Show the log', () => launch('activity', { job: a.job }), { icon: 'history' }), p?.bad && [log1('Show the log'), btn('Try again', async () => { await run(a, 'update'); if (inside && shown === id) manage(id); }, { icon: 'refresh-cw', kind: 'primary' })], !p?.bad && (up ? btn('Restart', () => run(a, 'restart'), { icon: 'rotate-cw' }) : btn('Start', () => run(a, 'start'), { icon: 'play' })), ['running', 'partial'].includes(a.state) && btn('Stop', () => run(a, 'stop'), { icon: 'square' }), !p?.bad && [btn('Update', () => run(a, 'update'), { icon: 'download' }), btn('Back up', () => backup(a), { icon: 'archive' })], btn('Uninstall', () => uninstall(a), { icon: 'trash-2', kind: 'danger' })),
        a.notes && note(a.notes),
        local && note(h('div', {}, h('p', {}, `This app only listens on the server itself, at port ${a.port}. To open it from here, either add a hostname for http://localhost:${a.port} in your Cloudflare Tunnel and enter it below, or run this on your computer and open http://localhost:${a.port}:`), h('code', { class: 'mono pickall' }, `ssh -L ${a.port}:localhost:${a.port} ${S.info.user || 'ubuntu'}@YOUR_SERVER_IP`))),
        h('div', { class: 'facts' }, a.port > 0 && fact('Port', a.port), a.port > 0 && fact('Reachable from', reach(a.bind)), fact('Installed', ago(d.app.installed))),
        sect('Backups', d.backups.length > 0, d.backups.length ? d.backups.map((b) => h('div', { class: 'line' }, h('div', { class: 'grow' }, when(b.when), h('p', {}, bytes(b.size))), ib('download', 'Download backup', () => download(b.path)), ib('undo-2', 'Restore this backup', () => confirm(`Restore ${a.name}?`, `Everything in the app goes back to ${when(b.when)}. Newer data is replaced.`, 'Restore', () => run(a, 'restore', { file: b.file }))), ib('trash-2', 'Delete backup', () => confirm('Delete this backup?', 'This cannot be undone.', 'Delete', async () => { await api(`apps/${id}`, { body: { action: 'delete-backup', file: b.file } }); manage(id); })))) : h('p', { class: 'muted' }, 'No backups yet. They are stored on this server, so download a copy to keep elsewhere.'), away.length > 0 && h('p', { class: 'muted small under1 wrap1' }, `Not in its backups: ${away.join(', ')}. The app Backups can copy such a folder too.`)),
        sect('Log', false, log, h('div', { class: 'under1' }, btn('Refresh', getLog, { icon: 'refresh-cw' }))),
        sect('Settings', false, field('Web address', url), field('Values', env, 'Passwords for this app are here. PORT and BIND decide where it listens'), field('Docker Compose file', yaml), btn('Save and apply', (e) => doing(e.currentTarget, async () => { const r = await api(`apps/${id}`, { method: 'PUT', body: { compose: yaml.value, env: env.value, url: url.value.trim() } }); jobStarted(r); toast('Applying your changes'); }), { kind: 'primary' })));
    });
  }
  // Refresh the status without wiping what is being typed.
  const upd = () => { if (inside) { const a = S.apps.find((x) => x.id === shown), s = box.querySelector('[data-state]'); if (a && s) fill(s, chip(a)); } else if (tab === 'mine') { mine(); bar(); } };
  /** The install is over. Whoever is writing on this page keeps it, only the card that said how far it is goes. */
  const fresh1 = () => { if (!box.contains(document.activeElement?.closest('textarea,input'))) return manage(shown); const c = box.querySelector('.coming1'); c?.nextElementSibling?.remove(); c?.remove(); };
  const ended = (e) => { if (inside && shown && e.detail.app === shown && S.apps.some((x) => x.id === shown)) refreshApps().then(() => { if (inside) fresh1(); }); };
  /** The next step of an install, without drawing the page again. */
  const step = (e) => {
    const a = S.apps.find((x) => x.id === e.detail); if (!a) return;
    if (inside) { if (shown === a.id) { const s = box.querySelector('[data-state]'), c = box.querySelector('.coming1'); if (s) fill(s, chip(a)); c?.draw(); if (c && !progress(a.id)) setTimeout(() => { if (inside && shown === a.id && c.isConnected && !progress(a.id)) fresh1(); }, 2500); } } else for (const c of box.querySelectorAll(`[data-comes="${CSS.escape(a.id)}"] .chip`)) c.replaceWith(chip(a));
  };
  document.addEventListener('apps', upd); document.addEventListener('job-end', ended); document.addEventListener('progress', step);
  ctx.onClose(() => { document.removeEventListener('apps', upd); document.removeEventListener('job-end', ended); document.removeEventListener('progress', step); });
  ctx.onpayload = (p) => (p.app ? manage(p.app) : p.see && see(p.see));
  ctx.body.append(top, box);
  if (ctx.payload?.app) manage(ctx.payload.app); else if (ctx.payload?.see) see(ctx.payload.see); else pick('discover');
} });
