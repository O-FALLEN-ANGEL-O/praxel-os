// All apps, in the four shapes the looks use: boards, a start menu, a list with groups, and the whole screen.
import { h, fill, icon, isPhone, ago, menu } from './core.js';
import { fit } from './pages.js';
import { prefs } from './prefs.js';
import { osOf } from './themes.js';
import { me as person, face } from './me.js';

/** One list for each person: the next one on this device need not know what you opened. */
const list1 = () => `praxel-recent${person.id === 'owner' ? '' : `-${person.id}`}`;
const recent = () => { try { return JSON.parse(localStorage.getItem(list1())) || []; } catch { return []; } };
/** Remembers on this device what was opened last. */
export function opened(id) { try { localStorage.setItem(list1(), JSON.stringify([[id, Date.now()], ...recent().filter(([x]) => x !== id)].slice(0, 12))); } catch { /* private mode */ } }

const groups = (l) => [['Your apps', 'boxes', l.filter((a) => a.docker || a.addon)], ['Tools', 'wrench', l.filter((a) => !a.docker && !a.addon && !a.link)], ['Websites', 'globe', l.filter((a) => a.link)]].filter(([, , x]) => x.length);
/** Arrow keys walk to the nearest thing in their direction. */
function walk(p, e) {
  const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key], at = document.activeElement;
  if (!d || e.altKey || e.ctrlKey || e.metaKey || (d[0] && at.matches('input'))) return; // left and right move the text cursor in the search field
  const mid = (b) => { const r = b.getBoundingClientRect(); return [(r.left + r.right) / 2, (r.top + r.bottom) / 2]; }, [x, y] = mid(at); let best = null, least = 1e9;
  for (const b of p.querySelectorAll('button:not(:disabled),input')) {
    if (b === at || !b.getClientRects().length) continue;
    const [u, v] = mid(b), along = (u - x) * d[0] + (v - y) * d[1], off = Math.abs((u - x) * d[1]) + Math.abs((v - y) * d[0]); if (along > 4 && along + off * 2.5 < least) { least = along + off * 2.5; best = b; }
  }
  if (best) { e.preventDefault(); best.focus({ preventScroll: true }); }
}

/** desk: { visible, find, button, launch, system, items } from the shell. `from` is the button that asked. */
export function allApps(desk, from) {
  const old = document.getElementById('pad'); if (old) return old.shut(true);
  const kind = isPhone() || !['start', 'list', 'grid'].includes(prefs.menu) ? 'boards' : prefs.menu, panel = kind === 'start' || kind === 'list', who = person.name || prefs.name;
  const search = h('input', { type: 'search', placeholder: 'Find an app', 'aria-label': 'Find an app', oninput: () => draw(search.value.trim()), onkeydown: (e) => { if (e.key === 'Enter') p.querySelector('.icons button.app,.rows button.app')?.click(); } });
  const match = (t) => desk.visible().filter((a) => `${a.name}`.toLowerCase().includes(t.toLowerCase())), none = (t, l) => !l.length && h('p', { class: 'none' }, `No app is called "${t}".`), title = (t) => h('h2', {}, t);
  const shut = (back) => { p.remove(); document.removeEventListener('pointerdown', out, true); if (back) from?.focus?.({ preventScroll: true }); };
  const out = (e) => { if (panel && !p.contains(e.target) && !from?.contains?.(e.target) && !e.target.closest?.('.pop')) shut(); };
  const me = () => h('button', { type: 'button', class: 'me', title: 'Your name, picture and password', onclick: () => desk.launch('settings', { tab: 'you' }) }, face({ ...person, name: who }), h('span', { class: 'cut' }, who));
  let draw, body;

  if (kind === 'start') {
    let all = false; const grid = h('div', { class: 'icons' }), rows = h('div', { class: 'rows' }), last = h('div', { class: 'rows two' }), head = h('h2', { class: 'grow' }), swap = h('button', { type: 'button', class: 'btn', onclick: () => { all = !all; draw(''); } });
    const lately = h('section', { class: 'last' }, title('Recent'), last);
    draw = (t) => {
      const l = match(t), list = all && !t, pins = prefs.dock.items.map(desk.find).filter(Boolean), more = desk.visible().filter((a) => !pins.some((x) => x.id === a.id));
      head.textContent = t ? 'Found' : all ? 'All apps' : 'Pinned'; fill(swap, all ? [icon('chevron-left'), 'Back'] : ['All apps', icon('chevron-right')]); swap.hidden = !!t; p.classList.toggle('whole', list || !!t);
      grid.hidden = list; rows.hidden = !list; lately.hidden = list || !!t;
      if (list) fill(rows, groups(l).map(([n, , x]) => [title(n), x.map(desk.button)])); else fill(grid, (t ? l : [...pins, ...more].slice(0, 18)).map(desk.button), none(t, l));
      if (!lately.hidden) { const seen = recent().map(([id, at]) => [desk.find(id), at]).filter(([a]) => a).slice(0, 6); fill(last, seen.length ? seen.map(([a, at]) => { const b = desk.button(a); b.append(h('small', { class: 'muted' }, ago(at / 1000))); return b; }) : h('p', { class: 'muted' }, 'What you open shows up here.')); }
    };
    body = [h('header', {}, search), h('div', { class: 'top1' }, head, swap), grid, rows, lately, h('footer', {}, me(), h('button', { type: 'button', class: 'ib', 'aria-label': 'Lock, sign out or restart', title: 'Lock, sign out or restart', 'aria-haspopup': 'menu', onclick: (e) => menu(desk.ends(), e.currentTarget) }, icon('power')))];
    setTimeout(() => { fit(grid, { key: 'pins' }); fit(rows, { key: 'every' }); });
  } else if (kind === 'list') {
    const rows = h('div', { class: 'rows' }), nav = h('nav', { class: 'groups', 'aria-label': 'Groups' }); let on = 'Favourites', wait;
    const sets = () => [['Favourites', 'star', prefs.dock.items.map(desk.find).filter(Boolean)], ...groups(desk.visible())];
    draw = (t) => {
      const s = sets(), l = t ? match(t) : (s.find(([n]) => n === on) || s[0])[2]; for (const b of nav.children) b.setAttribute('aria-pressed', String(!t && b.dataset.g === on));
      fill(rows, l.map(desk.button), none(t, l));
    };
    fill(nav, sets().map(([n, ic]) => h('button', { type: 'button', 'data-g': n, onclick: () => pick(n), onpointerenter: (e) => { if (e.pointerType === 'mouse') { clearTimeout(wait); wait = setTimeout(() => p.isConnected && pick(n), 140); } }, onpointerleave: () => clearTimeout(wait) }, icon(ic), h('span', {}, n))));
    const pick = (n) => { on = n; search.value = ''; draw(''); };
    const end = (x) => x && h('button', { type: 'button', onclick: () => { shut(); x.run(); } }, icon(x.icon), h('span', {}, x.short || x.label));
    body = [h('header', {}, me(), search), nav, rows, h('footer', {}, desk.items().filter((x) => x?.short).map(end))];
    setTimeout(() => fit(rows));
  } else {
    const grid = h('div', { class: 'icons' });
    draw = (t) => { const l = match(t); fill(grid, t || kind === 'grid' ? l.map(desk.button) : groups(l).map(([n, , x]) => [title(n), x.map(desk.button)]), none(t, l)); };
    body = [h('header', {}, h('h1', { class: kind === 'grid' ? 'sr' : '' }, 'All apps'), search), grid]; setTimeout(() => fit(grid));
  }

  const p = h('div', { id: 'pad', role: 'dialog', 'aria-label': osOf(prefs.os)?.start || 'All apps', 'data-kind': kind, 'data-at': prefs.style === 'taskbar' ? 'bar' : prefs.dock.pos, 'data-name': prefs.name,
    onclick: (e) => { if (!panel && (e.target === p || e.target.matches('.icons,header'))) shut(true); }, onkeydown: (e) => { if (e.key === 'Escape') { e.stopPropagation(); shut(true); } else walk(p, e); } }, body);
  p.shut = shut; draw(''); document.body.append(p); document.addEventListener('pointerdown', out, true);
  if (!matchMedia('(pointer:coarse)').matches || !panel) search.focus({ preventScroll: true });
}
