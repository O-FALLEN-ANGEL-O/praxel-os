import { h, fill, icon, thing, api, q, btn, ib, bytes, ago, when, seg, load, doing, confirm, toast, oops, empty, ask, dialog, field, menu, onMenu, note, base, parent, join, isPhone, loading, problem, link, sendFile, lift } from '../core.js';
import { register, launch, openWin } from '../shell.js';

const kind = (f) => { if (f.dir) return 'dir'; const x = f.name.split('.').pop().toLowerCase(); return /^(png|jpe?g|gif|webp|avif|ico)$/.test(x) ? 'image' : /^(mp4|m4v|webm)$/.test(x) ? 'video' : /^(mp3|m4a|ogg|opus|wav|flac)$/.test(x) ? 'audio' : x === 'pdf' ? 'pdf' : /\.(zip|tar|tgz|tar\.\w+)$/i.test(f.name) ? 'archive' : 'text'; };
/** The drawing for a file: folders and media by kind, text by what is written in it. */
const drawnAs = (f) => { const k = kind(f); if (k === 'dir') return 'folder'; if (k !== 'text') return k; const x = f.name.includes('.') ? f.name.split('.').pop().toLowerCase() : ''; return /^(csv|tsv|xlsx?|ods)$/.test(x) ? 'sheet' : /^(js|mjs|ts|css|html?|json|ya?ml|toml|sh|py|rs|go|c|h|sql|env|service|conf|xml)$/.test(x) || f.name === 'Dockerfile' ? 'code' : /^(txt|md|log|docx?|odt|rtf)$/.test(x) ? 'text' : 'file'; };
/** The same file manager works here and on any server you added: only the address differs. */
const at = (host) => (host ? `hosts/${host}/files` : 'files');
const rawUrl = (p, dl, host) => link(`${at(host)}/raw?${q({ path: p, dl: dl ? '1' : null })}`);
export const download = (p, host) => { const a = h('a', { href: rawUrl(p, true, host), download: base(p) }); document.body.append(a); a.click(); a.remove(); };
let clip = null; // shared by every Files window: { op, paths }

const send = (file, path, replace, onprogress, host) => sendFile(`${at(host)}/upload?${q({ path, replace: replace ? '1' : null })}`, file, onprogress);
register({ id: 'files', name: 'Files', icon: 'folder', w: 920, h: 580, multi: true, words: 'folder upload download trash', render(ctx) {
  const st = { path: '', list: [], sel: new Set(), view: localStorage.getItem('praxel-view') || 'grid', dots: false, sort: 'name', past: [], find: '', trash: false, home: '', host: ctx.payload?.host || '' };
  let hosts = []; const hostName = () => hosts.find((x) => x.id === st.host)?.name || 'This server';
  const crumbs = h('nav', { class: 'crumbs', 'aria-label': 'Folder path' }), main = h('div', { class: 'scroll col', tabindex: -1 }), side = h('nav', { class: 'side', 'aria-label': 'Places' }), foot = h('div', { class: 'bar foot1' });
  const pick = h('input', { type: 'file', multiple: true, hidden: true, onchange: () => { upload([...pick.files]); pick.value = ''; } });
  const search = h('input', { type: 'search', placeholder: 'Search here', 'aria-label': 'Search this folder and below', onkeydown: (e) => { if (e.key === 'Enter') find(search.value); }, oninput: () => { if (!search.value && st.find) go(st.path); } });
  const tools = h('div', { class: 'acts1' });
  const act = async (body, done) => { try { const r = await api(at(st.host), { body }); st.sel.clear(); await refresh(); done?.(r); return r; } catch (e) { oops(e); refresh(); } };
  const refresh = () => (st.trash ? openTrash() : go(st.path, true));
  const visit = (x) => { if (x.id === st.host) return; Object.assign(st, { host: x.id, path: '', past: [], sel: new Set() }); go('~'); };
  /** Up to three added servers stand in the list. With more, the list shows the one you are on and a menu with all of them. */
  const servers = () => {
    const all = [{ id: '', name: 'This server' }, ...hosts], one = (x) => h('button', { type: 'button', 'aria-current': String(x.id === st.host), onclick: () => visit(x) }, icon('server'), h('span', {}, x.name));
    return all.length < 5 ? all.map(one) : [one(all.find((x) => x.id === st.host) || all[0]), h('button', { type: 'button', 'aria-haspopup': 'menu', onclick: (e) => menu(all.map((x) => ({ label: x.name, icon: 'server', on: x.id === st.host, run: () => visit(x) })), e.currentTarget) }, icon('ellipsis'), h('span', {}, 'Other servers'))];
  };
  const places = () => fill(side, [['~', 'Home', 'house'], ['/', 'All files', 'hard-drive'], ['/srv', 'Services data', 'server'], ['/etc', 'Settings files', 'cog'], ['/var/log', 'Logs', 'logs']].map(([p, l, ic]) => h('button', { type: 'button', 'aria-current': String(!st.trash && (p === '~' ? st.home : p) === st.path), onclick: () => go(p) }, icon(ic), h('span', {}, l))), hosts.length > 0 && [h('hr'), servers()], h('span', { class: 'grow' }), !st.host && h('button', { type: 'button', 'aria-current': String(st.trash), onclick: openTrash }, icon('trash-2'), h('span', {}, 'Trash')));
  async function go(path, quiet) {
    st.trash = false; st.find = '';
    if (!quiet) { fill(main, loading()); st.sel.clear(); search.value = ''; }
    try {
      const r = await api(`${at(st.host)}?${q({ path })}`);
      if (!quiet && st.path && st.path !== r.path) st.past.push(st.path);
      Object.assign(st, { path: r.path, list: r.entries, home: r.home });
      ctx.setTitle(`${base(r.path) === '/' ? 'All files' : base(r.path)}${st.host ? ` on ${hostName()}` : ''}`); draw();
    } catch (e) { fill(main, problem(e, () => go(path))); }
  }
  async function find(t) {
    if (t.trim().length < 2) return;
    fill(main, loading());
    try { const r = await api(`${at(st.host)}/search?${q({ path: st.path, q: t })}`); st.find = t; st.list = r.entries; st.sel.clear(); draw(); if (r.more) toast('Showing the first matches. Search inside a smaller folder for the rest'); } catch (e) { oops(e); draw(); }
  }
  ctx.back = () => { if (st.find || st.trash) { go(st.path); return true; } if (st.path && st.path !== '/' && st.path !== st.home) { go(parent(st.path)); return true; } };
  const shown = () => st.list.filter((f) => st.dots || !f.name.startsWith('.')).sort((a, b) => b.dir - a.dir || (st.sort === 'size' ? b.size - a.size : st.sort === 'mtime' ? b.mtime - a.mtime : a.name.localeCompare(b.name, undefined, { numeric: true })));
  const selected = () => st.list.filter((f) => st.sel.has(f.path));
  function open(f) {
    if (f.dir) return go(f.path);
    const k = kind(f);
    if (k === 'archive') return itemMenu(f, main);
    if (k === 'pdf') return window.open(rawUrl(f.path, false, st.host), '_blank', 'noopener');
    if (k === 'text') return openWin(EDITOR, { path: f.path, host: st.host });
    openWin(VIEWER, { path: f.path, kind: k, host: st.host });
  }
  function itemMenu(f, at) {
    if (!st.sel.has(f.path)) { st.sel = new Set([f.path]); marks(); }
    const p = [...st.sel], one = p.length === 1;
    menu([
      one && { label: 'Open', icon: 'external-link', run: () => open(f), off: kind(f) === 'archive' }, one && !f.dir && { label: 'Edit as text', icon: 'pencil', run: () => openWin(EDITOR, { path: f.path, host: st.host }) },
      one && !st.host && kind(f) === 'archive' && { label: 'Extract here', icon: 'package', run: () => act({ op: 'extract', paths: p }, () => toast('Extracted into a new folder')) },
      one && !f.dir && { label: 'Download', icon: 'download', run: () => download(f.path, st.host) }, one && f.dir && { label: 'Open in Terminal', icon: 'terminal', run: () => launch('terminal', st.host ? { host: st.host, title: hostName() } : { cwd: f.path }) }, null,
      { label: 'Copy', icon: 'copy', run: () => { clip = { op: 'copy', paths: p, host: st.host }; draw(); } }, { label: 'Cut', icon: 'scissors', run: () => { clip = { op: 'move', paths: p, host: st.host }; draw(); } },
      one && { label: 'Rename', icon: 'pencil', run: () => ask('Rename', 'New name', f.name, async (name) => { await api(at(st.host), { body: { op: 'rename', paths: p, name } }); refresh(); }, 'Rename') },
      { label: 'Compress', icon: 'file-archive', run: () => ask('Compress', 'Archive name', one ? f.name : base(st.path), async (name) => { await api(at(st.host), { body: { op: 'compress', paths: p, name } }); refresh(); }, 'Compress') },
      one && { label: 'Details', icon: 'info', run: () => details(f) }, null, { label: st.host ? 'Delete' : 'Move to Trash', icon: 'trash-2', danger: true, run: () => trash(p) }], at);
  }
  const trash = (paths) => (st.host ? confirm(`Delete ${paths.length > 1 ? `${paths.length} items` : base(paths[0])}?`, `${hostName()} has no Trash here, so this cannot be undone.`, 'Delete for good', async () => { await api(at(st.host), { body: { op: 'delete', paths } }); st.sel.clear(); refresh(); }) : act({ op: 'trash', paths }, (r) => toast(paths.length > 1 ? `${paths.length} items moved to Trash` : `${base(paths[0])} moved to Trash`, { action: 'Undo', run: () => act({ op: 'restore', paths: r.undo }) })));
  function details(f) {
    const mode = h('input', { value: f.mode, pattern: '[0-7]{3,4}', class: 'mono' });
    dialog({ title: f.name, body: h('div', {}, h('div', { class: 'pic1' }, thing(drawnAs(f))), [['Location', parent(f.path)], ['Size', f.dir ? 'Folder' : bytes(f.size)], ['Changed', when(f.mtime)], ['Owner', f.owner], f.link && ['Type', 'Link to another item']].filter(Boolean).map(([k, v]) => h('div', { class: 'line' }, h('span', { class: 'muted', style: { width: '90px' } }, k), h('span', { class: 'wrap1' }, v))), field('Permissions', mode, '644 suits most files, 755 suits folders and programs')), actions: [{ label: 'Save', main: true, run: async () => { await api(at(st.host), { body: { op: 'chmod', paths: [f.path], name: mode.value } }); refresh(); } }] });
  }
  async function upload(files) {
    const to = st.path, to0 = st.host, bar = h('i'), text = h('span', { class: 'grow cut' });
    const line = h('div', { class: 'toast going' }, text, h('div', { class: 'track' }, bar));
    lift().append(line);
    // Ask before sending, so a big file is not sent only to be refused.
    const there = new Set(await api(`${at(st.host)}?${q({ path: to })}`).then((r) => r.entries.map((i) => i.name), () => []));
    const replace = (f) => new Promise((r) => { let v = false; dialog({ title: `Replace ${f.name}?`, body: h('p', { class: 'muted' }, 'A file with this name is already here.'), actions: [{ label: 'Replace', kind: 'danger', main: true, run: () => { v = true; } }], onclose: () => r(v) }); });
    let n = 0;
    for (const f of files) {
      const p = join(to, f.name), prog = (a, b) => { text.textContent = `Uploading ${f.name} (${Math.round(a * 100 / (b || 1))}%)`; bar.style.setProperty('--v', a / (b || 1)); };
      prog(0, 1);
      try {
        const over = there.has(f.name); if (over && !await replace(f)) continue;
        await send(f, p, over, prog, to0).catch(async (e) => { if (e.status !== 409 || !await replace(f)) throw e; await send(f, p, true, prog, to0); });
        n++;
      } catch (e) { oops(e); }
    }
    line.remove();
    if (n) toast(n > 1 ? `${n} files uploaded` : 'File uploaded');
    if (st.path === to) refresh();
  }
  const marks = () => { main.querySelectorAll('[data-p]').forEach((e) => e.setAttribute('aria-selected', String(st.sel.has(e.dataset.p)))); drawFoot(); };
  let lastPick = null;
  function wire(e, f) {
    e.dataset.p = f.path; e.setAttribute('role', e.tagName === 'TR' ? 'row' : 'option'); e.tabIndex = 0; e.setAttribute('aria-selected', String(st.sel.has(f.path)));
    e.addEventListener('click', (v) => {
      if (v.target.closest('.ib')) return;
      const touch = matchMedia('(pointer:coarse)').matches;
      if (v.shiftKey && lastPick) { const l = shown().map((x) => x.path), [a, b] = [l.indexOf(lastPick), l.indexOf(f.path)].sort((x, y) => x - y); l.slice(a, b + 1).forEach((x) => st.sel.add(x)); } else if (v.ctrlKey || v.metaKey || (touch && st.sel.size)) { if (!st.sel.delete(f.path)) st.sel.add(f.path); } else if (touch) return open(f); else st.sel = new Set([f.path]);
      lastPick = f.path; marks();
    });
    e.addEventListener('dblclick', () => open(f));
    e.addEventListener('keydown', (v) => { if (v.target !== e) return; if (v.key === 'Enter') open(f); else if (v.key === ' ') { v.preventDefault(); if (!st.sel.delete(f.path)) st.sel.add(f.path); marks(); } });
    onMenu(e, (v) => itemMenu(f, v));
    e.draggable = !matchMedia('(pointer:coarse)').matches;
    e.addEventListener('dragstart', (v) => { if (!st.sel.has(f.path)) { st.sel = new Set([f.path]); marks(); } v.dataTransfer.setData('application/x-praxel', JSON.stringify([...st.sel])); v.dataTransfer.effectAllowed = 'move'; });
    if (f.dir) dropOn(e, f.path);
    return e;
  }
  function dropOn(e, path) {
    const to = () => path || st.path;
    e.addEventListener('dragover', (v) => { if (st.trash) return; v.preventDefault(); v.stopPropagation(); e.classList.add('drop'); });
    e.addEventListener('dragleave', () => e.classList.remove('drop'));
    e.addEventListener('drop', (v) => {
      v.preventDefault(); v.stopPropagation(); e.classList.remove('drop');
      const inside = v.dataTransfer.getData('application/x-praxel');
      if (inside) { const p = JSON.parse(inside).filter((x) => x !== to() && parent(x) !== to()); if (p.length) act({ op: 'move', paths: p, to: to() }); } else if (v.dataTransfer.files.length && !path) upload([...v.dataTransfer.files]);
    });
  }
  /** A long path keeps its end in sight: the folders that find no room wait in a small menu. */
  let trim = () => {}; new ResizeObserver(() => trim()).observe(crumbs);
  function path() {
    const parts = st.path.split('/').filter(Boolean), to = (i) => () => go(`/${parts.slice(0, i).join('/')}`); let from = 0;
    const root = h('button', { type: 'button', onclick: to(0), 'aria-label': st.host ? `All files on ${hostName()}` : 'All files' }, icon('hard-drive'), st.host && ` ${hostName()}`);
    const more = h('button', { type: 'button', class: 'more1', 'aria-label': 'Folders before this one', 'aria-haspopup': 'menu', onclick: (e) => menu([{ label: st.host ? hostName() : 'All files', icon: 'hard-drive', run: to(0) }, ...parts.slice(0, from).map((p, i) => ({ label: p, icon: 'folder', run: to(i + 1) }))], e.currentTarget) }, icon('ellipsis'));
    const steps = parts.map((p, i) => [icon('chevron-right'), h('button', { type: 'button', title: p, 'aria-current': i === parts.length - 1 ? 'location' : null, onclick: to(i + 1) }, p)]);
    const show = (n) => { from = n; root.hidden = n > 0; more.hidden = !n; steps.forEach((s, i) => s.forEach((e) => e.toggleAttribute('hidden', i < n))); }, tight = () => [...crumbs.children].some((e) => e.localName === 'button' && e.scrollWidth > e.clientWidth);
    fill(crumbs, root, more, steps);
    trim = () => { show(0); while (from < parts.length - 1 && tight()) show(from + 1); };
    trim();
  }
  function draw() {
    fill(tools, ib(st.view === 'grid' ? 'list' : 'layout-grid', st.view === 'grid' ? 'Show as list' : 'Show as icons', () => { st.view = st.view === 'grid' ? 'list' : 'grid'; localStorage.setItem('praxel-view', st.view); draw(); }), ib('plus', 'New', (e) => newMenu(e.currentTarget)));
    path(); places();
    const v = shown(), what = st.find ? `Nothing matches "${st.find}"` : 'This folder is empty';
    if (!v.length) fill(main, empty(st.find ? 'search' : 'folder', what, st.find ? 'Look in a folder further up, or try fewer letters.' : 'Drop files here, or upload them.', !st.find && btn('Upload files', () => pick.click(), { icon: 'upload', kind: 'primary' })));
    else if (st.view === 'grid') fill(main, h('div', { class: 'fgrid', role: 'listbox', 'aria-label': 'Files', 'aria-multiselectable': 'true' }, v.map((f) => wire(h('div', { class: `f ${f.dir ? 'dir' : ''}`, title: f.name }, kind(f) === 'image' && f.size < 3e6 ? h('img', { src: rawUrl(f.path, false, st.host), alt: '', loading: 'lazy' }) : thing(drawnAs(f)), h('span', {}, f.name)), f))));
    else {
      const th = (k, l, c = '') => h('th', { class: c }, h('button', { type: 'button', 'aria-pressed': String(st.sort === k), onclick: () => { st.sort = k; draw(); } }, l));
      fill(main, h('table', { 'aria-multiselectable': 'true' }, h('thead', {}, h('tr', {}, th('name', 'Name'), th('size', 'Size', 'r'), th('mtime', 'Changed', 'hide-s'), h('th', { class: 'hide-s' }, 'Owner'), h('th', {}, h('span', { class: 'sr' }, 'Actions')))), h('tbody', {}, v.map((f) => wire(h('tr', {}, h('td', {}, h('div', { class: 'fi' }, thing(drawnAs(f)), h('span', { class: 'cut' }, st.find ? f.path : f.name))), h('td', { class: 'r' }, f.dir ? '' : bytes(f.size)), h('td', { class: 'hide-s' }, ago(f.mtime)), h('td', { class: 'hide-s' }, f.owner), h('td', { class: 'r' }, ib('ellipsis', `Actions for ${f.name}`, (e) => itemMenu(f, e.currentTarget)))), f)))));
    }
    drawFoot();
  }
  function drawFoot() {
    const s = selected(), one = s.length === 1;
    foot.hidden = false;
    if (st.trash) return;
    fill(foot, h('span', { class: 'muted small grow num' }, s.length ? `${s.length} selected${s.some((f) => !f.dir) ? `, ${bytes(s.reduce((n, f) => n + (f.dir ? 0 : f.size), 0))}` : ''}` : `${shown().length} items`),
      s.length > 0 && [one && !s[0].dir && ib('download', 'Download', () => download(s[0].path, st.host)), ib('trash-2', st.host ? 'Delete' : 'Move to Trash', () => trash(s.map((f) => f.path))), ib('ellipsis', 'More', (e) => itemMenu(s[0], e.currentTarget)), ib('x', 'Clear selection', () => { st.sel.clear(); marks(); })],
      clip && clip.host === st.host && !st.find && [btn(`Paste ${clip.paths.length > 1 ? `${clip.paths.length} items` : base(clip.paths[0])}`, async (e) => { const { host: _h, ...c } = clip; await doing(e.currentTarget, async () => { await api(at(st.host), { body: { ...c, to: st.path } }); if (c.op === 'move') clip = null; await refresh(); }); }, { icon: 'clipboard-paste' }), ib('x', 'Forget copied items', () => { clip = null; drawFoot(); })]);
  }
  function newMenu(e) {
    menu([{ label: 'Upload files', icon: 'upload', run: () => pick.click() }, { label: 'New folder', icon: 'folder-plus', run: () => ask('New folder', 'Name', 'New folder', async (name) => { await api(at(st.host), { body: { op: 'mkdir', to: st.path, name } }); refresh(); }, 'Create') },
      { label: 'New file', icon: 'file-plus', run: () => ask('New file', 'Name', 'untitled.txt', async (name) => { await api(at(st.host), { body: { op: 'touch', to: st.path, name } }); refresh(); }, 'Create') }, null,
      { label: 'Open Terminal here', icon: 'terminal', run: () => launch('terminal', st.host ? { host: st.host, title: hostName() } : { cwd: st.path }) }, { label: st.dots ? 'Hide hidden files' : 'Show hidden files', icon: st.dots ? 'eye-off' : 'eye', run: () => { st.dots = !st.dots; draw(); } }, { label: 'Refresh', icon: 'refresh-cw', run: refresh }], e);
  }
  async function openTrash() {
    st.trash = true; st.sel.clear(); ctx.setTitle('Trash'); places(); trim = () => {}; fill(crumbs, h('b', {}, 'Trash')); fill(tools);
    await load(main, () => api('files/trash'), (l) => {
      fill(foot, h('span', { class: 'muted small grow' }, `${l.length} items`), l.length > 0 && btn('Empty Trash', () => confirm('Empty the Trash?', `${l.length} items will be deleted for good.`, 'Delete for good', async () => { await api(at(st.host), { body: { op: 'erase', paths: l.map((x) => x.id) } }); openTrash(); }), { kind: 'danger' }));
      return l.length ? h('div', {}, l.map((x) => h('div', { class: 'row' }, thing(drawnAs(x)), h('div', { class: 'grow' }, h('div', { class: 'name1' }, x.name), h('div', { class: 'muted small cut' }, `${parent(x.path)}, ${ago(x.when)}`)), h('div', { class: 'acts' }, ib('undo-2', `Put ${x.name} back`, () => act({ op: 'restore', paths: [x.id] }, () => toast(`${x.name} is back in its folder`))), ib('x', `Delete ${x.name} for good`, () => confirm(`Delete ${x.name} for good?`, 'This cannot be undone.', 'Delete for good', async () => { await api(at(st.host), { body: { op: 'erase', paths: [x.id] } }); openTrash(); })))))) : empty('trash', 'The Trash is empty', 'Things you delete wait here until you empty it.');
    });
  }
  ctx.body.append(h('div', { class: 'bar' }, ib('arrow-left', 'Back', () => { if (st.trash || st.find) return go(st.path); const p = st.past.pop(); if (p) { st.path = ''; go(p); } }, { class: 'hide-s' }), ib('arrow-up', 'Up one folder', () => go(parent(st.path))), crumbs, search, tools), h('div', { class: 'split' }, side, h('div', { class: 'col pane1' }, main, foot)), pick);
  dropOn(main, null);
  main.addEventListener('click', (e) => { if (e.target === main || e.target.classList.contains('fgrid')) { st.sel.clear(); marks(); } });
  main.addEventListener('contextmenu', (e) => { if (!st.trash && !e.target.closest('[data-p]')) { e.preventDefault(); newMenu(e); } });
  ctx.el.addEventListener('keydown', (e) => {
    if (e.target.closest('input,textarea') || st.trash) return;
    const p = [...st.sel], c = e.ctrlKey || e.metaKey;
    if (e.key === 'Delete' && p.length) trash(p); else if (e.key === 'F2' && p.length === 1) ask('Rename', 'New name', base(p[0]), async (name) => { await api(at(st.host), { body: { op: 'rename', paths: p, name } }); refresh(); }, 'Rename');
    else if (c && e.key === 'a') { e.preventDefault(); shown().forEach((f) => st.sel.add(f.path)); marks(); } else if (c && e.key === 'c' && p.length) { clip = { op: 'copy', paths: p, host: st.host }; drawFoot(); } else if (c && e.key === 'x' && p.length) { clip = { op: 'move', paths: p, host: st.host }; drawFoot(); } else if (c && e.key === 'v' && clip && clip.host === st.host) act({ op: clip.op, paths: clip.paths, to: st.path }, () => { if (clip?.op === 'move') clip = null; drawFoot(); }); else if (e.key === 'Backspace') go(parent(st.path));
  });
  api('hosts').then((r) => { hosts = r.hosts; places(); }).catch(() => {});
  const o = ctx.payload?.open;
  go(ctx.payload?.path || (o ? parent(o) : '~'));
  if (o) { const f = { name: base(o), path: o }; setTimeout(() => open(f)); }
} });

const EDITOR = { id: 'editor', name: 'Editor', icon: 'pencil', thing: 'text', w: 780, h: 560, multi: true, render(ctx) {
  const { path, host } = ctx.payload, name = base(path);
  let stamp, saved = '';
  const area = h('textarea', { class: 'editor', spellcheck: false, autocapitalize: 'off', autocomplete: 'off', 'aria-label': `Contents of ${name}`, oninput: () => mark(), onkeyup: () => pos(), onclick: () => pos() });
  const where = h('span', { class: 'muted small num hide-s' }), state = h('span', { class: 'muted small', role: 'status' });
  const pos = () => { const t = area.value.slice(0, area.selectionStart).split('\n'); where.textContent = `Line ${t.length}, column ${t.at(-1).length + 1}`; };
  const mark = () => { const d = area.value !== saved; ctx.setTitle(`${name}${d ? ' (edited)' : ''}`); state.textContent = d ? 'Not saved' : 'Saved'; keep.disabled = !d; };
  const save = (force) => doing(keep, async () => {
    try { const text = area.value; const r = await api(`${at(host)}/text`, { method: 'PUT', body: { path, text, stamp: force ? null : stamp } }); stamp = r.stamp; saved = text; } catch (e) { if (e.status !== 409) throw e; confirm('Replace the newer version?', `${name} changed on the server after you opened it. Saving replaces those changes.`, 'Replace', () => { save(true); }); }
  }).then(mark);
  const keep = btn('Save', () => save(), { kind: 'primary', icon: 'save' });
  area.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key === 's') { e.preventDefault(); save(); }
    if (e.key === 'Tab' && !e.shiftKey && !e.ctrlKey) { e.preventDefault(); document.execCommand('insertText', false, /\.(ya?ml|json|js|ts|html|css)$/.test(name) ? '  ' : '\t'); }
    if (e.key === 'Escape') keep.focus(); // Tab is used for typing, so Escape leaves the text
  });
  ctx.guard = () => area.isConnected && area.value !== saved;
  ctx.setTitle(name);
  const box = h('div', { class: 'pane1', style: { display: 'flex' } });
  ctx.body.append(h('div', { class: 'bar' }, state, h('span', { class: 'grow' }), where, ib('download', 'Download', () => download(path, host)), keep), box);
  load(box, () => api(`${at(host)}/text?${q({ path })}`), (r) => { area.value = saved = r.text.replace(/\r\n/g, '\n'); if (r.text.includes('\r\n')) state.textContent = 'Windows line endings will be saved as Unix'; stamp = r.stamp; keep.disabled = true; setTimeout(() => { area.setSelectionRange(0, 0); if (!isPhone()) area.focus(); pos(); }); return area; });
} };
const VIEWER = { id: 'viewer', name: 'Viewer', icon: 'image', thing: 'photo', w: 760, h: 560, multi: true, render(ctx) {
  const { path, kind: k, host } = ctx.payload, src = rawUrl(path, false, host), see = k === 'image' ? h('img', { src, alt: base(path) }) : h(k, { src, controls: true });
  ctx.setTitle(base(path));
  ctx.body.append(h('div', { class: 'bar' }, h('span', { class: 'muted small grow cut' }, parent(path)), btn('Download', () => download(path, host), { icon: 'download' })), h('div', { class: 'view' }, see));
  if (k === 'image') return;
  // Its address holds the key of a sign-in. After a lock there is another one, and it goes on where it was.
  const again = () => { const t = see.currentTime, on = !see.paused; see.src = rawUrl(path, false, host); see.addEventListener('loadedmetadata', () => { see.currentTime = t; if (on) see.play().catch(() => {}); }, { once: true }); };
  document.addEventListener('signed-in', again); ctx.onClose(() => document.removeEventListener('signed-in', again));
} };
