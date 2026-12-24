// Two devices changed the settings without knowing of each other. Nothing anyone wrote gets lost here: what was added or
// changed on either side stays. Only where both changed the very same thing does one win, the device that is saving.
// Tried out in tests/join.mjs.
const plain = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
/** The same words for the same content, whatever order its keys came in. Missing and null are one. */
const text = (v) => (Array.isArray(v) ? `[${v.map((x) => text(x))}]` : plain(v) ? `{${Object.keys(v).filter((k) => v[k] != null).sort().map((k) => `${JSON.stringify(k)}:${text(v[k])}`)}}` : JSON.stringify(v ?? null));
export const same = (a, b) => a === b || text(a) === text(b);
/** What tells the entries of a list apart: their id, or else what they say. The same twice is two entries. */
function names(l) { const n = new Map(); return l.map((x) => { const k = plain(x) && x.id != null ? `#${x.id}` : text(x), i = (n.get(k) || 0) + 1; n.set(k, i); return `${k} ${i}`; }); }
const byName = (l) => { const n = names(l); return new Map(l.map((x, i) => [n[i], x])); };

function lists(was, mine, theirs) {
  const w = byName(was), m = byName(mine), t = byName(theirs);
  // Taken away on one side and untouched on the other means gone. Whatever is new or was changed stays.
  const touched = (l, k) => l.has(k) && !(w.has(k) && same(l.get(k), w.get(k))), stays = (k) => (m.has(k) && t.has(k)) || touched(m, k) || touched(t, k);
  // The order of whoever moved something, and of this device when both did. The other's new entries go behind the one they stood behind there.
  const [a, b] = same([...m.keys()], [...w.keys()]) ? [t, m] : [m, t], out = [...a.keys()].filter(stays); let after = -1;
  for (const k of b.keys()) { if (stays(k) && !out.includes(k)) out.splice(after + 1, 0, k); if (out.includes(k)) after = out.indexOf(k); }
  return out.map((k) => (m.has(k) && t.has(k) ? join(w.get(k), m.get(k), t.get(k)) : m.get(k) ?? t.get(k)));
}
/** What becomes of `was` when this device made `mine` of it and another one `theirs`. */
export function join(was, mine, theirs, key) {
  if (same(mine, was) || same(mine, theirs)) return theirs;
  if (same(theirs, was)) return mine;
  if (Array.isArray(mine) && Array.isArray(theirs)) return lists(Array.isArray(was) ? was : [], mine, theirs);
  if (plain(mine) && plain(theirs)) {
    const w = plain(was) ? was : {}, out = {};
    for (const k of new Set([...Object.keys(theirs), ...Object.keys(mine)])) { const v = join(w[k], mine[k], theirs[k], k); if (v !== undefined) out[k] = v; }
    return out;
  }
  // The same note on two devices: line by line, so both keep what they wrote.
  if (key === 'text' && typeof mine === 'string' && typeof theirs === 'string') return lists(...[was, mine, theirs].map((x) => (typeof x === 'string' ? x : '').split('\n'))).join('\n');
  return mine ?? theirs;
}
/** Makes `old` say what `now` says, but keeps its objects: open dialogs, menus and widgets hold on to them. */
export function become(old, now) {
  if (Array.isArray(old) && Array.isArray(now)) { const had = byName(old), n = names(now); old.splice(0, old.length, ...now.map((x, i) => (had.has(n[i]) ? become(had.get(n[i]), x) : x))); return old; }
  if (plain(old) && plain(now)) { for (const k of Object.keys(old)) if (!(k in now)) delete old[k]; for (const k of Object.keys(now)) old[k] = become(old[k], now[k]); return old; }
  return now;
}
