// What the top bar of some looks has: menus for the open app. One Tab stop; arrow keys and the pointer switch menus.
import { h, fill, menuRows } from './core.js';
import { spot } from './zoom.js';

/** defs: [{ face, name, class, items() }]. The menu of each is made when it opens. */
export function menubar(defs) {
  let away = false, quiet = false, enter = null; // away: the window lost the focus, and getting it back is not a reason to open a menu
  addEventListener('blur', () => { away = true; }); addEventListener('focus', () => setTimeout(() => { away = false; }));
  const tabs = defs.map((d, i) => {
    const m = h('div', { class: 'menu mbm', role: 'menu', 'aria-label': d.name }), t = h('button', { type: 'button', role: 'menuitem', class: d.class, 'aria-haspopup': 'menu', 'aria-expanded': 'false', tabindex: i ? -1 : 0 }, d.face);
    m.popover = 'auto'; t.popoverTargetElement = m; return { t, m, d };
  });
  const isOpen = (x) => x.m.matches(':popover-open'), items = (x) => [...x.m.querySelectorAll('button:not(:disabled)')], show = (x) => { if (!isOpen(x)) x.m.showPopover(); };
  const move = (x, by) => { const to = tabs[(tabs.indexOf(x) + by + tabs.length) % tabs.length]; go(to); };
  const go = (to, ring) => { for (const y of tabs) { y.t.tabIndex = y === to ? 0 : -1; if (y !== to && isOpen(y)) y.m.hidePopover(); } to.t.focus({ preventScroll: true, ...(ring === false && { focusVisible: false }) }); show(to); };
  for (const x of tabs) {
    const { t, m, d } = x;
    m.addEventListener('beforetoggle', (e) => {
      quiet = true; setTimeout(() => { quiet = false; }); // focus that moves because a menu opens or closes must not open another one
      if (e.newState !== 'open') return;
      for (const y of tabs) y.t.tabIndex = y === x ? 0 : -1; if (document.activeElement !== t) t.focus({ preventScroll: true, focusVisible: false }); // where the focus goes back to
      fill(m, menuRows(d.items(), () => m.hidePopover())); const r = spot(t); m.style.left = `${r.left}px`; m.style.top = `${r.bottom}px`;
    });
    m.addEventListener('toggle', (e) => {
      const on = e.newState === 'open'; t.setAttribute('aria-expanded', String(on)); if (!on) return;
      if (enter === x) { enter = null; items(x)[0]?.focus({ preventScroll: true }); } else if (document.activeElement !== t && !m.contains(document.activeElement)) t.focus({ preventScroll: true, focusVisible: false });
    });
    t.addEventListener('mousedown', (e) => e.preventDefault()); // the click opens it; the focus alone would open it first and the click close it again
    t.addEventListener('click', (e) => { if (!e.detail && !isOpen(x)) enter = x; });
    t.addEventListener('focus', (e) => { if (away || quiet || m.contains(e.relatedTarget)) return; show(x); });
    t.addEventListener('blur', (e) => { if (!m.contains(e.relatedTarget) && isOpen(x)) setTimeout(() => { if (!m.contains(document.activeElement) && document.activeElement !== t && !m.matches(':hover')) m.hidePopover(); }); });
    t.addEventListener('pointerenter', () => { if (!isOpen(x) && tabs.some(isOpen)) go(x, false); });
    t.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { e.preventDefault(); move(x, e.key === 'ArrowRight' ? 1 : -1); } else if (['ArrowDown', 'Home', 'End'].includes(e.key)) { e.preventDefault(); show(x); items(x).at(e.key === 'End' ? -1 : 0)?.focus({ preventScroll: true }); }
    });
    m.addEventListener('keydown', (e) => {
      const l = items(x), i = l.indexOf(document.activeElement), to = { ArrowDown: l[(i + 1) % l.length], ArrowUp: l.at(i - 1), Home: l[0], End: l.at(-1) }[e.key];
      if (to) { e.preventDefault(); to.focus({ preventScroll: true }); } else if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') { e.preventDefault(); move(x, e.key === 'ArrowRight' ? 1 : -1); }
    });
    m.addEventListener('pointermove', (e) => { const b = e.target.closest('button'); if (b && b !== document.activeElement) b.focus({ preventScroll: true, focusVisible: false }); });
    m.addEventListener('focusout', (e) => { if (e.relatedTarget && !m.contains(e.relatedTarget) && e.relatedTarget !== t && isOpen(x)) m.hidePopover(); });
  }
  return h('div', { class: 'mb', role: 'menubar', 'aria-label': 'Menus' }, tabs.map(({ t, m }) => [t, m]));
}
