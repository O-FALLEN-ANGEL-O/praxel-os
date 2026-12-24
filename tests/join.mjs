// What becomes of the settings when two devices change them at the same time. Runs on any computer: node tests/join.mjs
import { join, become, same } from '../ui/js/join.js';

let good = 0, bad = 0; const ok = (n, v, m) => { if (v) good++; else { bad++; console.log(`FAIL ${n}`, JSON.stringify(m)); } };
const is = (n, a, b) => ok(n, same(a, b), a), both = (was, a, b) => join(was, a, b), W = (id, more) => ({ id, kind: 'note', ...more });

is('different things: both count', both({ a: 1, b: 1 }, { a: 2, b: 1 }, { a: 1, b: 2 }), { a: 2, b: 2 });
is('the same thing: this device wins', both({ a: 1 }, { a: 2 }, { a: 3 }), { a: 2 });
is('deep inside too', both({ d: { pos: 'left', size: 5 } }, { d: { pos: 'right', size: 5 } }, { d: { pos: 'left', size: 9 } }), { d: { pos: 'right', size: 9 } });
is('what one takes away is gone', both({ l: { x: 1, y: 2 } }, { l: { y: 2 } }, { l: { x: 1, y: 2, z: 3 } }), { l: { y: 2, z: 3 } });
is('unless the other changed it', both({ l: { x: 1 } }, { l: {} }, { l: { x: 2 } }), { l: { x: 2 } });
is('the order of keys means nothing', both([{ text: 'a', done: true }], [{ done: true, text: 'a' }, { text: 'mine' }], [{ text: 'a', done: true }, { text: 'theirs' }]), [{ text: 'a', done: true }, { text: 'theirs' }, { text: 'mine' }]);
is('two new list entries', both([], [{ text: 'milk' }], [{ text: 'bread' }]), [{ text: 'bread' }, { text: 'milk' }]);
is('ticked here, added there', both([{ text: 'milk' }], [{ text: 'milk', done: true }], [{ text: 'eggs' }, { text: 'milk' }]), [{ text: 'eggs' }, { text: 'milk', done: true }]);
is('taken away here, added there', both([{ text: 'a' }, { text: 'b' }], [{ text: 'b' }], [{ text: 'a' }, { text: 'b' }, { text: 'c' }]), [{ text: 'b' }, { text: 'c' }]);
is('the same entry twice stays twice', both(['x', 'x'], ['x', 'x', 'y'], ['z', 'x', 'x']), ['z', 'x', 'x', 'y']);
is('moved here, changed there', both([W(1), W(2)], [W(2), W(1)], [W(1, { text: 'hi' }), W(2)]), [W(2), W(1, { text: 'hi' })]);
is('taken away here, written on there', both([W(1), W(2)], [W(2)], [W(1, { text: 'hi' }), W(2)]), [W(1, { text: 'hi' }), W(2)]);
is('one note, two lines', both(W(1, { text: 'a' }), W(1, { text: 'a\nmine' }), W(1, { text: 'theirs\na' })), W(1, { text: 'theirs\na\nmine' }));
is('one note, the same line', both(W(1, { text: 'call' }), W(1, { text: 'call Ann' }), W(1, { text: 'call Ben' })), W(1, { text: 'call Ben\ncall Ann' }));
is('names are not glued together', both({ os: '' }, { os: 'mac' }, { os: 'kde' }), { os: 'mac' });
const w1 = W(1, { text: 'a' }), live = { widgets: [w1, W(2)], dock: { items: ['a', 'b'] }, gone: 1 }, { widgets, dock } = live;
become(live, { widgets: [W(3), W(1, { text: 'b' })], dock: { items: ['b'] }, todo: [] });
ok('the objects on the screen stay the same ones', live.widgets === widgets && live.widgets[1] === w1 && live.dock === dock && w1.text === 'b', live); is('and say what is new', live, { widgets: [W(3), W(1, { text: 'b' })], dock: { items: ['b'] }, todo: [] });

// Any two devices, doing anything.
let s = 7; const rnd = (n) => { s = (s * 48271) % 2147483647; return s % n; }, copy = structuredClone; let next = 100;
function change(p, who) {
  const q = copy(p), wrote = [], took = [];
  for (let i = 1 + rnd(4); i > 0; i--) {
    const l = q.widgets, at = l.length ? rnd(l.length) : 0, line = `${who}${next++}`;
    [() => { l.splice(at, 0, W(`w${next++}`, { text: line })); wrote.push(line); }, () => { if (l[at]) { l[at].text = [...(l[at].text ? l[at].text.split('\n') : []), line].join('\n'); wrote.push(line); } }, () => { if (l[at]) took.push(...l.splice(at, 1)); }, () => { l.push(...l.splice(at, 1)); },
      () => { q.todo.unshift({ text: line }); wrote.push(line); }, () => { if (q.todo.length) { const t = q.todo[rnd(q.todo.length)]; t.done = !t.done; } }, () => { q.dock.size = 30 + rnd(40); }, () => { q[`k${rnd(3)}`] = line; }][rnd(8)]();
  }
  const all = JSON.stringify(q); return { q, wrote: wrote.filter((x) => all.includes(`${x}"`) || all.includes(`${x}\\n`)), took: took.filter((w) => p.widgets.some((x) => same(x, w))) };
}
let state = { widgets: [W('w1', { text: 'first' }), W('w2')], todo: [{ text: 'one' }], dock: { size: 50 } }, lost = 0, back = 0, uneven = 0, twice = 0;
for (let i = 0; i < 4000; i++) {
  const a = change(state, 'a'), b = change(state, 'b'), r = join(state, copy(a.q), copy(b.q)), all = JSON.stringify(r);
  lost += [...a.wrote, ...b.wrote].filter((x) => !all.includes(x) && !Object.values(a.q).includes(x)).filter((x) => !Object.values(b.q).includes(x)).length;
  back += a.took.filter((w) => b.q.widgets.some((x) => same(x, w)) && r.widgets.some((x) => x.id === w.id)).length;
  const ids = r.widgets.map((w) => w.id); twice += ids.length - new Set(ids).size;
  // Whoever hears of the result has the same afterwards.
  const there = copy(b.q); become(there, copy(join(b.q, there, r))); uneven += !same(there, r);
  state = r.widgets.length > 12 || r.todo.length > 12 ? { ...r, widgets: r.widgets.slice(0, 3).map((w) => ({ ...w, text: 'short' })), todo: r.todo.slice(0, 2) } : r;
}
ok('4000 times two devices: nothing written is lost', !lost, lost); ok('what was taken away does not come back', !back, back); ok('no widget is there twice', !twice, twice); ok('and both end up with the same', !uneven, uneven);
console.log(`${good} passed, ${bad} failed`); process.exit(bad ? 1 : 0);
