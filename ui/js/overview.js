// All open windows side by side. They are the windows themselves, only smaller, so what they show goes on.
import { h, fill, ib, tile, isPhone, toast } from './core.js';
import { still, unit, placeOf, shrink, settle, stand, leave } from './motion.js';

let on = null, ending;
/** Something about the windows has changed. */
export const lookAgain = () => on?.draw();
/** Something else wants the screen. Answers whether it was open. */
export function endOverview() { const was = !!on; on?.shut(); return was; }
const NAME = 42, sum = (l) => l.reduce((a, b) => a + b, 0), top = (l) => Math.max(...l.map((x) => x.r.h));
/** In rows, so that all are as large as they can be. Each stays about where it was: higher up, further left. */
function inRows(l, W, H) {
  const gap = Math.max(18, Math.min(40, W * .025)), high = [...l].sort((a, b) => a.r.y + a.r.h / 2 - b.r.y - b.r.h / 2); let best = null;
  for (let n = 1; n <= l.length; n++) {
    const per = Math.ceil(l.length / n), rows = Array.from({ length: Math.ceil(l.length / per) }, (_, i) => high.slice(i * per, (i + 1) * per).sort((a, b) => a.r.x + a.r.w / 2 - b.r.x - b.r.w / 2));
    const s = Math.min(.9, (H - gap - rows.length * (gap + NAME)) / sum(rows.map(top)), ...rows.map((x) => (W - gap * (x.length + 1)) / sum(x.map((v) => v.r.w)))); if (!best || s > best.s + .001) best = { s, rows };
  }
  const { s, rows } = best; let y = (H - sum(rows.map((x) => top(x) * s + NAME)) - gap * (rows.length - 1)) / 2;
  for (const x of rows) { let at = (W - sum(x.map((v) => v.r.w * s)) - gap * (x.length - 1)) / 2; const h1 = top(x) * s; for (const v of x) { v.v = { x: at, y: y + h1 - v.r.h * s, w: v.r.w * s, h: v.r.h * s }; at += v.v.w + gap; } y += h1 + NAME + gap; }
  return rows.flat();
}
/** On a phone one after another, like cards. */
function inOneRow(l, W, H, at) {
  const flat = H < 500, s = Math.min(.7, (H - NAME - (flat ? 40 : 116)) / l[0].r.h), w = l[0].r.w * s, step = w + 18;
  l.forEach((x, i) => { x.v = { x: (W - w) / 2 + (i - at) * step, y: (H - x.r.h * s - NAME - (flat ? 0 : 44)) / 2, w, h: x.r.h * s }; }); return step;
}

/** windows() gives the open ones: { app, el, min }. focus(w) and close(w) as in the shell, button(w): where it lies on the shelf. */
export function overview({ windows, focus, close, button }) {
  if (on) return on.shut();
  if (!windows().length) return toast('No window is open');
  document.getElementById('pad')?.shut(); clearTimeout(ending); document.querySelector('.ov-back')?.remove();
  const before = document.activeElement, behind = [...document.querySelectorAll('#home,#dock,#bar,#wins')], back = h('div', { class: 'ov-back' }), cards = h('div', { class: 'ov-cards' });
  let list = [], at = 0, step = 0, start = null, slid = 0, let2 = 0, first = true;
  const name = (w) => w.el.getAttribute('aria-label') || w.app.name, picks = () => [...cards.querySelectorAll('.ov-pick')], mine = () => Math.max(0, [...cards.children].findIndex((c) => c.contains(document.activeElement)));
  const turn = (to) => { to = Math.max(0, Math.min(list.length - 1, to)); const by = (to - at) * step + slid; at = to; slid = 0; draw(false, by); };
  const card = (x, i) => h('div', { class: `ov-slot ${step && i !== at ? 'aside' : ''}`, style: { left: `${x.v.x}px`, top: `${x.v.y}px`, width: `${x.v.w}px`, height: `${x.v.h}px` } },
    h('button', { type: 'button', class: 'ov-pick', 'aria-label': x.w.min ? `${name(x.w)}, minimized` : name(x.w), onclick: () => { if (isPhone() && i !== at) turn(i); else shut(x.w); } }, h('span', { class: 'ov-name' }, tile(x.w.app), h('span', { class: 'cut' }, name(x.w)))),
    ib('x', `Close ${name(x.w)}`, () => close(x.w)));
  /** at once: the screen has changed its size. by: how far the cards have to come from the side. */
  function draw(now, by = 0) {
    const have = windows(), k = mine(), held = list[k]?.w, inside = layer.contains(document.activeElement); if (!have.length) return shut();
    const fresh = have.filter((w) => w.el.hidden); for (const w of fresh) w.el.hidden = false;
    const W = innerWidth / unit(), H = innerHeight / unit(), l = have.map((w) => ({ w, r: placeOf(w.el) })), top1 = have.reduce((a, b) => (+b.el.style.zIndex > +a.el.style.zIndex ? b : a));
    if (isPhone()) { list = l; if (first) at = have.indexOf(top1); at = Math.min(at, l.length - 1); step = inOneRow(l, W, H, at); } else { list = inRows(l, W, H); step = 0; }
    fill(cards, list.map(card)); fill(pages, step > 0 && list.length > 1 && [ib('chevron-left', 'Previous window', () => turn(at - 1), { disabled: at === 0 }), h('span', { class: 'num' }, `${at + 1} of ${list.length}`), ib('chevron-right', 'Next window', () => turn(at + 1), { disabled: at === list.length - 1 })]);
    for (const x of list) shrink(x.w.el, x.v, { now, fresh: fresh.includes(x.w) });
    if (!still() && !now) cards.animate(by ? { translate: [`${by}px 0px`, '0px 0px'] } : { opacity: [0, 0, 1] }, { duration: by ? 180 : 260, easing: 'cubic-bezier(.2,.8,.2,1)' });
    if (first || inside) { const i = step ? at : list.findIndex((x) => x.w === (first ? top1 : held)); picks()[i < 0 ? Math.min(k, list.length - 1) : i]?.focus({ preventScroll: true }); } first = false; // the one beside a closed one
  }
  function shut(w) {
    if (!on) return; on = null; removeEventListener('resize', again); removeEventListener('keydown', key, true); layer.remove(); back.classList.add('off'); for (const e of behind) e.inert = false;
    for (const x of windows()) if (x !== w && x.min) leave(x.el, button(x), () => { if (x.min) x.el.hidden = true; }); else if (!x.min) settle(x.el);
    if (w) focus(w);
    const end = () => { document.body.classList.remove('over'); back.remove(); }; if (still()) end(); else ending = setTimeout(end, 230);
    if (w && !w.el.contains(document.activeElement)) { if (w.el.contains(before)) before.focus({ preventScroll: true }); else { w.el.tabIndex = -1; w.el.focus({ preventScroll: true }); } } else if (!w && before?.isConnected) before.focus({ preventScroll: true });
  }
  /** The nearest one in the direction of the arrow. */
  function walk(d) {
    const i = mine(), m = (v) => [v.x + v.w / 2, v.y + v.h / 2], [x, y] = m(list[i].v); let best = -1, least = 1e9;
    list.forEach((c, k) => { const [u, v] = m(c.v), along = (u - x) * d[0] + (v - y) * d[1], off = Math.abs((u - x) * d[1]) + Math.abs((v - y) * d[0]); if (k !== i && along > 4 && along * 2 > off && along + off * 2 < least) { least = along + off * 2; best = k; } });
    if (best >= 0) picks()[best].focus({ preventScroll: true });
  }
  const key = (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey || document.querySelector('dialog[open],#login')) return; // a question is asked on top, or it is locked
    const d = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[e.key];
    if (e.key === 'Escape') shut(); else if (d) { if (step) turn(at + (d[0] || d[1])); else walk(d); } else if (e.key === 'Delete') cards.children[mine()].querySelector('.ib').click();
    else if (e.key === 'Tab') { const b = [...layer.querySelectorAll('.ov-slot:not(.aside) button,.ov-pages button:not(:disabled)')], i = b.indexOf(document.activeElement); b.at((i + (e.shiftKey ? -1 : 1)) % b.length).focus({ preventScroll: true }); } else return; // it holds the keyboard until it is left
    e.preventDefault(); e.stopPropagation();
  };
  // A finger pulls the row of cards along.
  const grab = (e) => { if (!step || list.length < 2 || e.target.closest('.ib')) return; start = e.clientX / unit(); slid = 0; for (const x of list) { stand(x.w.el); x.t = x.w.el.style.translate.split(' ').map(parseFloat); } layer.addEventListener('pointermove', pull); };
  const pull = (e) => { slid = e.clientX / unit() - start; if (Math.abs(slid) < 8) slid = 0; cards.style.translate = `${slid}px 0`; for (const x of list) x.w.el.style.translate = `${x.t[0] + slid}px ${x.t[1] || 0}px`; };
  const let1 = (e) => { layer.removeEventListener('pointermove', pull); cards.style.translate = ''; if (!slid) return; let2 = performance.now(); turn(at - (e.type === 'pointerup' && Math.abs(slid) > 48 ? Math.sign(slid) : 0)); };
  const pages = h('nav', { class: 'ov-pages', 'aria-label': 'Windows' });
  const layer = h('div', { id: 'over', role: 'dialog', 'aria-modal': 'true', 'aria-label': 'Open windows', onclick: (e) => { if (!e.target.closest?.('button')) shut(); }, onpointerdown: grab, onpointerup: let1, onpointercancel: let1 }, cards, pages);
  layer.addEventListener('click', (e) => { if (performance.now() - let2 < 300) { e.stopPropagation(); e.preventDefault(); } }, true); // the end of a pull is not a press
  const again = () => draw(true); addEventListener('resize', again); addEventListener('keydown', key, true);
  document.body.classList.add('over'); for (const e of behind) e.inert = true; document.body.append(back, layer); on = { draw, shut }; draw();
}
