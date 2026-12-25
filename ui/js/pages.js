// Makes any content fit the space it has. What does not fit goes on further pages, so nothing scrolls away.
// No imports, because add-ons get this file too (praxel.pages).

/** Things that scroll inside their own frame, because their length has no limit. */
const OWN = ':scope>.log,:scope>.editor,:scope>.term,:scope>.chat,:scope>iframe,:scope>.scroll,:scope>.split';
const HEAD = 'h1,h2,h3', ABOVE = 'h1,h2,h3,.lead1', known = new WeakMap(), kept = new Map();
const seen = (e) => !e.hidden && !e.classList.contains('pgbar') && !e.classList.contains('sr') && e.localName !== 'style';
const kids = (e) => [...e.children].filter(seen);

/** The smallest pieces that stay whole. A box is only taken apart when it is too tall for one page. */
function pieces(root, room) {
  const units = [], boxes = [];
  const walk = (box, chain) => {
    const all = kids(box);
    all.forEach((e, i) => {
      if (e.localName === 'thead' || e.matches('.bar') || (i === 0 && chain.length && all.length > 1 && e.matches(HEAD) && box.matches('.card'))) return; // shown again on every page of its box
      if (can(e, room)) { const b = { el: e, n: 0 }; boxes.push(b); walk(e, [...chain, b]); } else units.push({ el: e, chain });
    });
  };
  walk(root, []);
  return { units, boxes };
}
function can(e, room) {
  if (e.matches('.instruments')) return e.getBoundingClientRect().height > room; // gauges stay side by side while they can
  if (e.childElementCount < 1 || e.matches('.empty,button,a,label,pre,svg,select,textarea,.line,.row,.seg,.chart,.meters,.empty,.pick,.note,tr,p,.log,.term,.f,[data-whole]')) return false;
  if (e.matches('.pad,.stack,.cards,.fgrid,.grid,.icons,.widgets,.yard,.gates,.signs,.racks,.book,.keytags,.board1,table,tbody')) return true;
  const c = getComputedStyle(e); if (c.display.includes('flex') && !c.flexDirection.startsWith('column') && c.flexWrap === 'nowrap') return false;
  return e.getBoundingClientRect().height > room * .55;
}

/** A window that is on its way (js/motion.js) is measured as if it stood at its place already. */
function standing(root, look) { const w = root.closest('.way:not(.stands)'); if (!w) return look(); w.classList.add('stands'); try { return look(); } finally { w.classList.remove('stands'); } }
/** A heading, or the line under it that introduces the rest of its box. */
const leads = (u, next) => u.el.matches(ABOVE) || (u.el.matches('h2+p,h3+p') && next.chain.includes(u.chain.at(-1)));

/** opts: key keeps the page when the element is made again, units gives the pieces in reading order (null: leave it alone), limit gives the tallest it may be, dense tries a tighter look before a second page, side is for columns that run from top to bottom and leave on the right. */
export function fit(root, opts = {}) {
  if (known.has(root)) return known.get(root);
  let units = [], boxes = [], ends = [0], page = 0, on = [0, 0], big = [], name = '', size = '', last = 0, moved = 0, start = null, turned = 0;
  const make = (tag, cls, label) => { const e = document.createElement(tag); e.className = cls; if (label) e.setAttribute('aria-label', label); return e; };
  const arrow = (label, d, by) => { const b = make('button', 'ib', label); b.type = 'button'; b.title = label; b.innerHTML = `<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="${d}"/></svg>`; b.onclick = () => go(page + by); return b; };
  const prev = arrow('Previous page', 'm15 18-6-6 6-6', -1), next = arrow('Next page', 'm9 18 6-6-6-6', 1), count = make('span', 'num');
  const bar = make('nav', 'pgbar', 'Pages'); count.setAttribute('aria-live', 'polite'); bar.append(prev, count, next);

  const show = (a, b) => {
    for (let i = Math.min(a, on[0]); i < Math.max(b, on[1]); i++) {
      const was = i >= on[0] && i < on[1], is = i >= a && i < b;
      if (was !== is) { units[i].el.classList.toggle('pg-off', !is); units[i].chain.forEach((c) => { c.n += is ? 1 : -1; }); }
    }
    on = [a, b]; for (const c of boxes) c.el.classList.toggle('pg-off', c.n === 0);
  };
  const here = () => kids(root).filter((e) => !e.classList.contains('pg-off'));
  /** Where the content ends. In a dialog the arrows follow right after it, so the space below the last field counts. */
  const bottom = () => Math.max(0, ...here().map((e) => e.getBoundingClientRect().bottom + (opts.limit ? (parseFloat(getComputedStyle(e).marginBottom) || 0) * (root.getBoundingClientRect().height / root.offsetHeight || 1) : 0)));
  const height = () => { if (opts.limit) return opts.limit(); const r = root.getBoundingClientRect(), z = r.height / (root.offsetHeight || 1) || 1, pad = parseFloat(getComputedStyle(root).paddingBottom) || 0; bar.style.bottom = `${pad}px`; return r.height - pad * z; };
  const past = (lim) => { const a = root.getBoundingClientRect(), v = bottom() - a.top - lim; return opts.side ? Math.max(v, ...here().map((e) => e.getBoundingClientRect().right - a.right)) : v; };
  const calm = () => { for (const e of big.splice(0)) { e.classList.remove('pg-big'); e.style.maxHeight = ''; } };
  function clear() { calm(); for (const u of units) u.el.classList.remove('pg-off'); for (const b of boxes) b.el.classList.remove('pg-off'); units = []; boxes = []; on = [0, 0]; }

  function layout() {
    const r = root.getBoundingClientRect(); if (!r.height && !opts.limit) return;
    const first = units[on[0]]?.el, focus = root.contains(document.activeElement) && document.activeElement;
    clear();
    const own = opts.units ? opts.units() : root.querySelector(OWN) ? null : undefined;
    const wait = root.querySelector(':scope>.sk'); root.classList.toggle('pg', own !== null || !!wait); if (own === null || wait) { bar.remove(); ends = [0]; page = 0; return; }
    const room = height(); root.style.minHeight = ''; if (opts.dense) { root.classList.remove('dense'); if (past(room) > 1) root.classList.add('dense'); }
    if (own) { const b = new Map(); units = own.map((el) => { const chain = []; for (let p = el.parentElement; p && p !== root; p = p.parentElement) { if (!b.has(p)) b.set(p, { el: p, n: 0 }); chain.push(b.get(p)); } return { el, chain }; }); boxes = [...b.values()]; } else ({ units, boxes } = pieces(root, room));
    for (const u of units) u.chain.forEach((c) => { c.n++; });
    const n = units.length; on = [0, n]; size = `${Math.round(r.width)}x${Math.round(room)}`;
    const now = [...root.querySelectorAll('h1,h2,h3,th')].map((e) => e.textContent.replace(/[\d.,%]+/g, '')).join('|'), same = now === name; name = now;
    if (past(room) <= 1) { bar.remove(); ends = [0, n]; page = 0; return; }
    if (n === 1) { // one piece, such as a long text: it scrolls inside its own frame
      const x = units[0].el; bar.remove(); ends = [0, 1]; page = 0; x.style.maxHeight = `${Math.max(80, (x.getBoundingClientRect().height - past(room)) / (r.width / (root.offsetWidth || 1) || 1))}px`; x.classList.add('pg-big'); big.push(x); return;
    }
    if (bar.parentElement !== root) root.append(bar);
    if (opts.limit) root.style.minHeight = `${room / (r.width / (root.offsetWidth || 1) || 1)}px`;
    const space = room - thick(), over = () => past(space);
    // Where every piece stands while all of them show. One look, and a first guess for each page that is mostly right: each try after it lays out the page again.
    const at = units.map((u) => u.el.getBoundingClientRect()), free = space - Math.max(0, at[0].top - r.top);
    const likely = (s) => {
      let e = s, low = 0; const far = r.right + at[s].left - at[0].left;
      while (e < n && (opts.side ? at[e].right <= far : (low = Math.max(low, at[e].bottom)) - at[s].top <= free)) e++;
      return Math.max(1, e - s);
    };
    ends = [0];
    for (let s = 0, step = 0; s < n;) {
      if (n > 240 && step) { s = Math.min(n, s + step); ends.push(s); continue; } // long lists have rows of one height
      const holdsTo = (e) => { show(s, e); return over() <= 1; };
      let ok = s, no = n + 1, by = likely(s);
      while (ok < n && no > n) { const e = Math.min(n, ok + by); if (holdsTo(e)) { by = ok === s ? 1 : by * 2; ok = e; } else no = e; }
      for (let d = 1; ok === s && no - d > s; d *= 2) if (holdsTo(no - d)) ok = no - d; else no -= d;
      while (no <= n && no - ok > 1) { const m = (ok + no) >> 1; if (holdsTo(m)) ok = m; else no = m; }
      if (ok === s) { // one piece is taller than the page: only then does that piece scroll, inside itself
        show(s, s + 1); const x = units[s].el, z = x.getBoundingClientRect().height / (x.offsetHeight || 1) || 1;
        x.style.maxHeight = `${Math.max(80, (x.getBoundingClientRect().height - over()) / z)}px`; x.classList.add('pg-big'); big.push(x); ok = s + 1;
        // What stands beside it on the same line needs no page of its own.
        for (const top = x.getBoundingClientRect().top, was = Math.max(1, over()); ok < n; ok++) {
          show(s, ok + 1); const y = units[ok].el; if (Math.abs(y.getBoundingClientRect().top - top) > 3) break;
          y.style.maxHeight = x.style.maxHeight; y.classList.add('pg-big'); if (over() > was + .5) { y.classList.remove('pg-big'); y.style.maxHeight = ''; break; }
          big.push(y);
        }
      }
      while (ok < n && ok - s > 1 && leads(units[ok - 1], units[ok])) ok--; // a heading stays with what follows it
      if (!own && ok < n) { // and a small box is not cut in two when it can start the next page whole
        const c = units[ok].chain.at(-1), at = c ? units.findIndex((u) => u.chain.includes(c)) : -1;
        if (c?.el.matches('.card') && at > s && at < ok) { const left = units.filter((u) => u.chain.includes(c)).length; if (left <= 4) ok = at; }
      }
      step = ok - s; s = ok; ends.push(s);
    }
    const holds = (el) => { const i = units.findIndex((u) => u.el === el || u.el.contains(el)); return i < 0 ? -1 : ends.findLastIndex((x) => x <= i); };
    let to = focus && focus !== document.body ? holds(focus) : -1; if (to < 0 && first?.isConnected) to = holds(first);
    if (to < 0) to = same ? page : opts.key && !last ? kept.get(opts.key) || 0 : opts.key ? page : 0;
    last = 1; draw(to);
  }
  function draw(p) {
    page = Math.max(0, Math.min(p, ends.length - 2)); if (opts.key) kept.set(opts.key, page);
    show(ends[page], ends[page + 1]); count.textContent = `${page + 1} of ${ends.length - 1}`; prev.disabled = page === 0; next.disabled = page === ends.length - 2;
    root.dispatchEvent(new Event('turn', { bubbles: true }));
  }
  const thick = () => (bar.parentElement !== root || getComputedStyle(bar).flexDirection === 'column' ? 0 : bar.getBoundingClientRect().height); // beside the content on a phone held sideways
  const lim = () => height() - thick();
  function go(p) { if (!units.length) run(); if (p < 0 || p > ends.length - 2 || p === page) return; draw(p); moved = Date.now(); if (standing(root, () => past(lim())) > 1 && !big.some((e) => units[on[0]]?.el === e)) run(); }

  /** A form asks for a field on another page: turn to it, then let the browser point at it. */
  const reveal = (el) => { const i = units.findIndex((u) => u.el.contains(el)); if (i < 0 || (i >= on[0] && i < on[1])) return false; go(ends.findLastIndex((x) => x <= i)); return true; };
  root.addEventListener('invalid', (e) => { if (Date.now() - turned < 300) return e.preventDefault(); if (reveal(e.target)) { e.preventDefault(); turned = Date.now(); setTimeout(() => { turned = 0; e.target.reportValidity(); }, 20); } }, true);
  const inner = (e) => { for (let x = e.target; x && x !== root; x = x.parentElement) if (x.scrollHeight > x.clientHeight + 2 && /auto|scroll/.test(getComputedStyle(x).overflowY)) return true; return false; };
  root.addEventListener('wheel', (e) => { if (e.ctrlKey || ends.length < 3 || inner(e) || Math.abs(e.deltaY) < 4) return; if (Date.now() - moved > 380) go(page + (e.deltaY > 0 ? 1 : -1)); }, { passive: true });
  root.addEventListener('touchstart', (e) => { start = e.touches.length === 1 && ends.length > 2 && !e.target.closest('input[type=range],.chart,.tabs,.crumbs') && !inner(e) ? [e.touches[0].clientX, e.touches[0].clientY] : null; }, { passive: true });
  root.addEventListener('touchend', (e) => { if (!start) return; const x = e.changedTouches[0].clientX - start[0], y = e.changedTouches[0].clientY - start[1], d = Math.abs(x) > Math.abs(y) ? x : y; start = null; if (Math.abs(d) > 48) go(page + (d < 0 ? 1 : -1)); }, { passive: true });
  root.addEventListener('keydown', (e) => { if (e.target.matches('textarea,select') || !['PageDown', 'PageUp'].includes(e.key)) return; e.preventDefault(); go(page + (e.key === 'PageDown' ? 1 : -1)); });

  const watch = new MutationObserver((l) => standing(root, () => {
    l = l.filter((m) => !bar.contains(m.target)); if (!l.length || l.every((m) => m.type === 'childList' && [...m.addedNodes, ...m.removedNodes].every((x) => x === bar) && bar.parentElement === root)) return;
    // Numbers that change inside a piece need no new pages while the page still fits.
    if (units.length && l.every((m) => units.some((u) => u.el !== m.target ? u.el.contains(m.target) : m.type !== 'attributes')) && past(lim()) <= 1) return;
    run();
  }));
  const eyes = { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['hidden', 'open'] };
  const run = () => { watch.disconnect(); try { standing(root, layout); } finally { watch.observe(root, eyes); } };
  const sized = () => standing(root, () => { const r = root.getBoundingClientRect(); if (r.width && size !== `${Math.round(r.width)}x${Math.round(height())}`) run(); });
  new ResizeObserver(sized).observe(root);
  if (opts.limit) { const f = () => (root.isConnected ? sized() : removeEventListener('resize', f)); addEventListener('resize', f); }
  // A picture that arrives asks for new pages only when this page has become too tall. One look for all that come together.
  let soon = 0; root.addEventListener('load', () => { soon ||= setTimeout(() => { soon = 0; if (root.isConnected && (!units.length || past(lim()) > 1)) run(); }, 60); }, true);
  // Another look has other type and other edges, although the room stays the same.
  let was = root.isConnected; const again = () => { if (root.isConnected) { was = true; run(); } else if (was) document.removeEventListener('pages', again); }; document.addEventListener('pages', again);
  const me = { run, go, reveal, get page() { return page; }, get pages() { return Math.max(1, ends.length - 1); } };
  known.set(root, me); run(); return me;
}
/** Every scrolling area that appears in here gets pages. */
export function fitAll(box) {
  const look = () => { if (box.isConnected) box.querySelectorAll('.scroll').forEach((e) => fit(e)); else if (seenOnce) m.disconnect(); if (box.isConnected) seenOnce = true; };
  let seenOnce = false; const m = new MutationObserver(look); m.observe(box, { childList: true, subtree: true }); look();
}
