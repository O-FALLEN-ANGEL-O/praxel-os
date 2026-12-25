// The calculator: an adding machine with a paper roll, and a page that converts sizes, times and temperatures.
import { h, fill, ib, seg, copyText } from '../core.js';
import { register } from '../shell.js';

// ---- Numbers as fractions of two whole numbers, so that nothing is rounded on the way ----
const gcd = (a, b) => { if (a < 0n) a = -a; while (b) [a, b] = [b, a % b]; return a || 1n; };
const frac = (n, d = 1n) => { if (!d) throw new Error('Nothing can be divided by 0'); if (d < 0n) { n = -n; d = -d; } const g = gcd(n, d); return [n / g, d / g]; };
const plus = ([a, b], [c, d]) => frac(a * d + c * b, b * d), times = ([a, b], [c, d]) => frac(a * c, b * d), over = ([a, b], [c, d]) => frac(a * d, b * c), minus = ([n, d]) => [-n, d];
const root = (n) => { if (n < 2n) return n; let x = 1n << BigInt((n.toString(2).length + 1) >> 1); for (;;) { const y = (x + n / x) >> 1n; if (y >= x) return x; x = y; } };
function sqrt([n, d]) {
  if (n < 0n) throw new Error('A number below 0 has no square root');
  const a = root(n), b = root(d); if (a * a === n && b * b === d) return [a, b];
  const far = 10n ** 40n; rough = true; return frac(root(n * d * far * far), d * far); // forty places are enough for anybody
}
/** Such a root is a hair too small, and √2 × √2 a hair less than 2. So what is that close to a short number is that number. */
let rough = false; const size = (n) => (n < 0n ? -n : n), near = ([a, b], [c, d]) => size(a * d - c * b) * 10n ** 30n < size(a * d);
const neat = (v) => { if (!rough) return v; const s = number(digits(v).replace('−', '-')); return near(v, s) ? s : v; }, less = (v, b) => (rough && near(v, b) ? [0n, 1n] : plus(v, minus(b)));
const number = (s) => { const [m, e = '0'] = s.toLowerCase().split('e'), [a, b = ''] = m.split('.'), k = Number(e); if (Math.abs(k) > 400) throw new Error('That number is too large'); const x = frac(BigInt(`${a || 0}${b}`), 10n ** BigInt(b.length)); return k < 0 ? over(x, [10n ** BigInt(-k), 1n]) : times(x, [10n ** BigInt(k), 1n]); };
/** A fraction in digits, with at most so many that count. */
export function digits([n, d], most = 14) {
  const neg = n < 0n; if (neg) n = -n; if (!n) return '0';
  const whole = String(n / d), lead = n >= d ? 0 : String((d - 1n) / n).length - 1;
  if (whole.length > 21 || lead > 9) { // too long to read: 1.5e30
    let e = whole.length - 1; if (lead) { e = -lead - 1; if (n * 10n ** BigInt(-e) >= d * 10n) e += 1; if (n * 10n ** BigInt(-e) < d) e -= 1; }
    const m = digits(e < 0 ? frac(n * 10n ** BigInt(-e), d) : frac(n, d * 10n ** BigInt(e)), most); return `${neg ? '−' : ''}${m}e${e}`;
  }
  const places = BigInt(n >= d ? Math.max(0, most - whole.length) : most + lead), k = 10n ** places, r = (2n * n * k + d) / (2n * d);
  const s = String(r).padStart(Number(places) + 1, '0'), a = s.slice(0, s.length - Number(places)), b = s.slice(s.length - Number(places)).replace(/0+$/, '');
  return `${neg ? '−' : ''}${a}${b ? `.${b}` : ''}`;
}
/** Groups of three, for the eye only. */
const wide = (s) => s.replace(/^(−?)(\d{5,})/, (_, m, a) => m + a.replace(/\B(?=(\d{3})+$)/g, '\u202f'));

// ---- A line such as "200 + 10%" ----
/** What other keyboards and other programs write, in the signs of this machine. */
export const clean = (s) => { s = s.replace(/[\s\u202f]/g, ''); if (/,\d{3}\D*,|,\d+\.|,.*,/.test(s)) s = s.replace(/,/g, ''); return s.replace(/sqrt|r/gi, '√').replace(/[*xX·]/g, '×').replace(/[/:]/g, '÷').replace(/[-–]/g, '−').replace(/,/g, '.').replace(/[^\d.+−×÷%()√eE]/g, ''); };
/** The value of a line. 200 + 10% is 220, 10 % 3 is what is left of a division, and a bracket at the end may stay open. */
export function work(line, last) {
  // The result before is not rounded when it goes on with it: 1 ÷ 3 = × 3 = is 1.
  rough = false; const s = clean(line), was = last && clean(last.text), neg = was?.[0] === '−', same = was && s.startsWith(was) && !/^[\d.e]/i.test(s.slice(was.length)) && [neg ? 2 : 1, neg ? minus(last.value) : last.value];
  const t = s.match(/\d+\.?\d*(?:e[+−]?\d+)?|\.\d+(?:e[+−]?\d+)?|[+−×÷%()√]|./gi) || []; let i = 0;
  const lost = () => new Error(i >= t.length ? 'Something is missing at the end' : `"${t[i]}" does not fit there`), digit = (x) => /^[\d.]*\d/.test(x || '');
  const atom = () => {
    const x = t[i];
    if (digit(x)) { i++; return same && i === same[0] ? same[1] : number(x.replace('−', '-')); }
    if (x === '(') { i++; const v = sum(); if (t[i] === ')') i++; else if (i < t.length) throw lost(); return v; }
    if (x === '√') { i++; return sqrt(atom()); }
    if (x === '−' || x === '+') { i++; const v = atom(); return x === '−' ? minus(v) : v; }
    throw lost();
  };
  const more = () => digit(t[i + 1]) || t[i + 1] === '(' || t[i + 1] === '√';
  let part = false; // the last factor was a percentage standing alone
  const factor = () => { let v = atom(); part = false; while (t[i] === '%' && !more()) { i++; v = over(v, [100n, 1n]); part = true; } return v; };
  const product = () => {
    let v = factor(), alone = part;
    for (;;) {
      const x = t[i];
      if (x === '×') { i++; v = neat(times(v, factor())); } else if (x === '÷') { i++; v = neat(over(v, factor())); } else if (x === '%') { i++; const b = factor(), q = neat(over(v, b)), w = q[0] / q[1]; v = less(v, times(b, [w, 1n])); } else if (x === '(' || x === '√') v = neat(times(v, factor())); else break;
      alone = false;
    }
    part = alone; return v;
  };
  const sum = () => { let v = product(); while (t[i] === '+' || t[i] === '−') { const up = t[i++] === '+'; let b = product(); if (part) b = times(v, b); v = less(v, up ? minus(b) : b); } part = false; return v; };
  const v = sum(); if (i < t.length) throw lost(); return v;
}

// ---- Units ----
const POW = (b, e) => BigInt(b) ** BigInt(e);
const UNITS = {
  size: ['Sizes', 'Disks and networks count in thousands, systems in steps of 1024. That is why a new disk looks smaller than its box says.',
    [['B', 'bytes', 1n], ['KB', 'kilobytes', POW(1000, 1)], ['KiB', 'kibibytes', POW(1024, 1)], ['MB', 'megabytes', POW(1000, 2)], ['MiB', 'mebibytes', POW(1024, 2)], ['GB', 'gigabytes', POW(1000, 3)], ['GiB', 'gibibytes', POW(1024, 3)], ['TB', 'terabytes', POW(1000, 4)], ['TiB', 'tebibytes', POW(1024, 4)]], 'GB', '500'],
  time: ['Times', '', [['s', 'seconds', 1n], ['min', 'minutes', 60n], ['h', 'hours', 3600n], ['d', 'days', 86400n], ['wk', 'weeks', 604800n]], 's', '86400'],
  heat: ['Temperatures', '', [['°C', 'Celsius'], ['°F', 'Fahrenheit'], ['K', 'Kelvin']], '°C', '65'],
};
const K = frac(27315n, 100n);
const toC = { '°C': (v) => v, '°F': (v) => times(plus(v, [-32n, 1n]), [5n, 9n]), K: (v) => plus(v, minus(K)) }, fromC = { '°C': (v) => v, '°F': (v) => plus(times(v, [9n, 5n]), [32n, 1n]), K: (v) => plus(v, K) };
const convert = (kind, v, from, to) => { if (kind === 'heat') return fromC[to](toC[from](v)); const by = (u) => UNITS[kind][2].find((x) => x[0] === u)[2]; return over(times(v, [by(from), 1n]), [by(to), 1n]); };
/** 90061 seconds as people say it: 1 day, 1 hour, 1 minute and 1 second. */
function spoken([n, d]) {
  let s = n / d; if (s < 60n) return ''; const l = [];
  for (const [w, k] of [['day', 86400n], ['hour', 3600n], ['minute', 60n], ['second', 1n]]) { const c = s / k; s %= k; if (c) l.push(`${wide(String(c))} ${w}${c === 1n ? '' : 's'}`); }
  return new Intl.ListFormat('en').format(l);
}

/** The paper stays in the machine when its window closes. */
const strip = [], now = { page: 'sum', line: '', done: false, kind: 'size', from: { size: 'GB', time: 's', heat: '°C' }, value: { size: '500', time: '86400', heat: '65' } };
const PAD = [['C', 'Start again', 'c'], ['(', 'Bracket open'], [')', 'Bracket close'], ['√', 'Square root'], ['⌫', 'Take the last one away', 'c'],
  ['7'], ['8'], ['9'], ['÷', 'Divided by', 'op'], ['%', 'Percent'], ['4'], ['5'], ['6'], ['×', 'Times', 'op'], ['=', 'The result', 'eq'], ['1'], ['2'], ['3'], ['−', 'Minus', 'op'], ['0'], ['00', 'Two zeros'], ['.', 'Point'], ['+', 'Plus', 'op']];

register({ id: 'calc', name: 'Calculator', icon: 'calculator', colors: ['#5E6E76', '#43525A'], w: 372, h: 590, guests: true, words: 'calculate sum add percent convert units bytes gib gigabyte seconds days temperature maths', render(ctx) {
  const box = h('div', { class: 'calc1' }), all = h('div', { class: 'calc0' }, h('div', { class: 'top2' }, seg([['sum', 'Calculator'], ['unit', 'Units']], now.page, (k) => { now.page = k; draw(); }, 'Page')), box); ctx.body.append(all);
  const touch = matchMedia('(pointer:coarse)').matches; let entry;
  // ---- The machine
  function machine() {
    let back = 0; // how many of the newest lines the paper is rolled down
    const paper = h('ol', { class: 'paper1', 'aria-label': 'Earlier results' }), up = ib('arrow-up', 'Earlier results', () => { back++; lines(); }), down = ib('arrow-down', 'Later results', () => { back--; lines(); });
    const roll = h('div', { class: 'roll1' }, paper), wind = h('div', { class: 'wind1' }, up, down), said = h('p', { class: 'sr', role: 'status' }), out = h('output', { class: 'out1', for: 'calc-line' });
    entry = h('input', { id: 'calc-line', class: 'line1', type: 'text', value: now.line, inputmode: touch ? 'none' : 'decimal', autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', enterkeyhint: 'done', 'aria-label': 'Calculation', placeholder: '0' });
    /** As many lines as fit, the newest at the bottom where the paper leaves the machine. */
    const lines = () => {
      const held = wind.contains(document.activeElement) && document.activeElement; // the end of the paper must not take the keyboard away
      back = Math.max(0, Math.min(back, strip.length - 1)); fill(paper, strip.slice(0, strip.length - back).map((x) => h('li', {}, h('button', { type: 'button', 'aria-label': `Take ${x.line} again`, title: 'Take this line again', onclick: () => take(x.line) }, x.line), h('button', { type: 'button', class: x.sum.startsWith('−') ? 'red' : '', 'aria-label': `Use ${x.sum}`, title: 'Use this number', onclick: () => use(x.sum) }, wide(x.sum)))));
      const l = [...paper.children].reverse(), high = roll.clientHeight, fit = (room) => { let tall = 0, n = 0; for (const e of l) { tall += e.offsetHeight; if (tall > room) break; n++; } return n; };
      // All of it with its torn edge, or the end of a roll that goes on upwards.
      let n = fit(high - 36); const torn = n === l.length; if (!torn) n = fit(high - 14); l.slice(n).forEach((e) => e.remove());
      const more = n < l.length; paper.classList.toggle('on', !torn); wind.hidden = !n || (!more && !back); up.disabled = !more; down.disabled = !back; if (held && held.disabled && !wind.hidden) (more ? up : down).focus();
    };
    const show = () => {
      now.line = entry.value; entry.dataset.long = entry.value.length > 28 ? '2' : entry.value.length > 18 ? '1' : '0'; out.classList.remove('bad');
      let v = ''; if (/[+−×÷%√(]/.test(entry.value.slice(1)) || entry.value.startsWith('√')) try { v = `= ${wide(digits(work(entry.value, now.last)))}`; } catch { /* the line is not at its end yet */ }
      out.style.setProperty('--n', Math.max(8, v.length)); fill(out, h('span', {}, v));
    };
    const put = (s) => { if (now.done && /^[\d.(√]/.test(s)) entry.value = ''; now.done = false; const a = entry.selectionStart ?? entry.value.length; entry.setRangeText(s, a, entry.selectionEnd ?? a, 'end'); show(); };
    /** A result from the paper goes behind a sign, or stands alone. */
    const use = (s) => { if (now.done || /[\d.)%]$/.test(entry.value)) entry.value = ''; now.done = false; put(s); if (!touch) entry.focus({ preventScroll: true }); };
    const take = (s) => { now.done = false; entry.value = s; show(); if (!touch) entry.focus({ preventScroll: true }); };
    const equals = () => {
      if (!entry.value) return;
      try { const line = entry.value, value = work(line, now.last), sum = digits(value); now.last = { text: sum, value }; if (strip.at(-1)?.line !== line && line !== sum) { strip.push({ line, sum }); if (strip.length > 60) strip.shift(); back = 0; lines(); } entry.value = sum; show(); now.done = true; said.textContent = `${line} = ${sum}`; }
      catch (e) { out.textContent = said.textContent = e.message; out.classList.add('bad'); }
    };
    const back1 = () => { now.done = false; const a = entry.selectionStart, b = entry.selectionEnd; if (a !== b) entry.setRangeText('', a, b, 'end'); else if (a) entry.setRangeText('', a - 1, a, 'end'); show(); };
    const clear = () => { now.done = false; now.last = null; entry.value = ''; show(); };
    const press = (k) => (k === '=' ? equals() : k === 'C' ? clear() : k === '⌫' ? back1() : put(k));
    entry.addEventListener('beforeinput', (e) => { const s = e.data ?? e.dataTransfer?.getData('text/plain'); if (s == null || !e.cancelable) { now.done = false; return; } e.preventDefault(); const c = clean(s); if (c) put(c); });
    entry.addEventListener('input', () => { const c = clean(entry.value); if (c !== entry.value) entry.value = c; show(); });
    // With the keyboard anywhere in this window, digits and signs belong to the line.
    box.onkeydown = (e) => {
      if (e.ctrlKey || e.metaKey || e.altKey) { if ((e.ctrlKey || e.metaKey) && e.key === 'c' && String(getSelection()) === '' && entry.selectionStart === entry.selectionEnd) { e.preventDefault(); copy(); } return; }
      if (e.key === 'Escape' && entry.value) { e.preventDefault(); e.stopPropagation(); clear(); } else if (e.target === entry) { if (e.key === 'Enter' || e.key === '=') { e.preventDefault(); equals(); } } else if (e.key === 'Backspace') { e.preventDefault(); back1(); } else if (e.key === '=') equals(); else if (e.key.length === 1 && e.key !== ' ') { const c = clean(e.key); if (c) { e.preventDefault(); put(c); } }
    };
    const copy = () => { let v = entry.value; try { v = digits(work(v, now.last)); } catch { /* then the line as it is */ } if (v) copyText(v.replace('−', '-'), `Copied ${wide(v)}`); };
    const pad = h('div', { class: 'keys2', role: 'group', 'aria-label': 'Keys' }, PAD.map(([k, name, kind = '']) => h('button', { type: 'button', class: `btn k-${kind || 'n'}${kind === 'eq' ? ' primary' : ''}`, 'aria-label': name, onclick: () => press(k) }, k)));
    pad.addEventListener('pointerdown', (e) => { if (e.pointerType === 'mouse') e.preventDefault(); }); // the cursor stays in the line
    fill(box, roll, h('div', { class: 'show1' }, entry, h('div', {}, wind, out, ib('copy', 'Copy the result', () => { copy(); if (!touch) entry.focus({ preventScroll: true }); }))), pad, said);
    show(); requestAnimationFrame(lines); new ResizeObserver(lines).observe(roll);
    if (!touch) requestAnimationFrame(() => { entry.focus({ preventScroll: true }); entry.setSelectionRange(entry.value.length, entry.value.length); });
  }
  // ---- The page with units
  function units() {
    box.onkeydown = null; const [, about, l] = UNITS[now.kind], from = () => now.from[now.kind];
    const n = h('input', { id: 'unit-n', type: 'text', inputmode: 'decimal', value: now.value[now.kind], autocomplete: 'off', spellcheck: 'false', enterkeyhint: 'done', oninput: () => { now.value[now.kind] = n.value; list(); } });
    const u = h('select', { id: 'unit-u', onchange: () => { now.from[now.kind] = u.value; list(); } }, l.map(([k, name]) => h('option', { value: k, selected: k === from() }, name[0].toUpperCase() + name.slice(1)))), rows = h('div', { class: 'units1', 'data-kind': now.kind }), words = h('p', { class: 'muted small' });
    const list = () => {
      let v; try { v = work(n.value || '0'); } catch { v = null; }
      fill(rows, l.map(([k, name]) => { const s = v ? digits(convert(now.kind, v, from(), k), 7) : ''; return h('button', { type: 'button', 'aria-label': `Copy ${s} ${name}`, 'aria-current': k === from() ? 'true' : null, disabled: !v, onclick: () => copyText(s.replace('−', '-'), `Copied ${wide(s)}`) }, h('b', {}, v ? wide(s) : '…'), h('span', {}, k)); }));
      words.textContent = now.kind === 'time' && v ? spoken(convert('time', v, from(), 's')) : about;
    };
    list();
    fill(box, h('div', { class: 'scroll' }, h('div', { class: 'pad stack' }, h('div', { class: 'wrapseg' }, seg(Object.entries(UNITS).map(([k, x]) => [k, x[0]]), now.kind, (k) => { now.kind = k; units(); }, 'What to convert')), h('div', { class: 'pair' }, h('div', { class: 'field' }, h('label', { for: 'unit-n' }, 'Number'), n), h('div', { class: 'field' }, h('label', { for: 'unit-u' }, 'Unit'), u)), rows, words)));
  }
  const draw = () => { all.dataset.page = now.page; (now.page === 'sum' ? machine : units)(); }; draw();
} });
