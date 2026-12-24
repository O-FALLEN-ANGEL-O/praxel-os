// QR codes for the camera of a phone: bytes, error correction M, up to 213 characters. No imports.

/** For each size: check bytes in a block, blocks, and message bytes in the first and in the later blocks. */
const SIZES = [[10, 1, 16], [16, 1, 28], [26, 1, 44], [18, 2, 32], [24, 2, 43], [16, 4, 27], [18, 4, 31], [22, 2, 38, 2], [22, 3, 36, 2], [26, 4, 43, 1]];
const MIDS = [[], [6, 18], [6, 22], [6, 26], [6, 30], [6, 34], [6, 22, 38], [6, 24, 42], [6, 26, 46], [6, 28, 50]];
const room = ([, a, n, b = 0], v) => a * n + b * (n + 1) - (v > 9 ? 3 : 2);

/** Numbers of the field with 256 elements that the check bytes are made of. */
const EXP = [], LOG = [];
for (let i = 0, x = 1; i < 255; i++) { EXP[i] = x; LOG[x] = i; x = (x << 1) ^ (x > 127 ? 0x11D : 0); }
const times = (a, b) => (a && b ? EXP[(LOG[a] + LOG[b]) % 255] : 0);
function checks(data, n) {
  let g = [1]; for (let i = 0; i < n; i++) { const k = [...g, 0]; g.forEach((c, j) => { k[j + 1] ^= times(c, EXP[i]); }); g = k; }
  const r = [...data, ...Array(n).fill(0)];
  for (let i = 0; i < data.length; i++) { const f = r[i]; if (f) g.forEach((c, j) => { r[i + j] ^= times(c, f); }); }
  return r.slice(data.length);
}
/** The message with its length in front, filled up, cut into blocks and shuffled together with their check bytes. */
function words(bytes, v) {
  const [ec, a, n, b = 0] = SIZES[v - 1], all = a * n + b * (n + 1), bits = [];
  const put = (x, len) => { for (let i = len - 1; i >= 0; i--) bits.push((x >> i) & 1); };
  put(4, 4); put(bytes.length, v > 9 ? 16 : 8); bytes.forEach((x) => put(x, 8)); put(0, Math.min(4, all * 8 - bits.length)); while (bits.length % 8) bits.push(0);
  const d = []; for (let i = 0; i < bits.length; i += 8) d.push(parseInt(bits.slice(i, i + 8).join(''), 2));
  for (let x = 0xEC; d.length < all; x ^= 0xEC ^ 0x11) d.push(x);
  const parts = []; for (let i = 0, at = 0; i < a + b; i++) { const len = i < a ? n : n + 1; parts.push(d.slice(at, at + len)); at += len; }
  const ends = parts.map((p) => checks(p, ec)), out = [];
  for (let i = 0; i <= n; i++) for (const p of parts) if (i < p.length) out.push(p[i]);
  for (let i = 0; i < ec; i++) for (const e of ends) out.push(e[i]);
  return out;
}
const MASKS = [(x, y) => (x + y) % 2, (x, y) => y % 2, (x) => x % 3, (x, y) => (x + y) % 3, (x, y) => ((x / 3 | 0) + (y / 2 | 0)) % 2, (x, y) => (x * y) % 2 + (x * y) % 3, (x, y) => ((x * y) % 2 + (x * y) % 3) % 2, (x, y) => ((x + y) % 2 + (x * y) % 3) % 2];
/** How hard a pattern is to read: long runs, blocks, shapes like the corner marks, and too much of one colour. */
function trouble(m) {
  const n = m.length; let t = 0, dark = 0;
  for (const flip of [0, 1]) for (let i = 0; i < n; i++) {
    let line = ''; for (let j = 0; j < n; j++) line += flip ? m[j][i] : m[i][j];
    for (const r of line.match(/0{5,}|1{5,}/g) || []) t += r.length - 2;
    for (const k of ['10111010000', '00001011101']) for (let j = line.indexOf(k); j >= 0; j = line.indexOf(k, j + 1)) t += 40;
  }
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) { dark += m[y][x]; if (x && y && m[y][x] === m[y - 1][x] && m[y][x] === m[y][x - 1] && m[y][x] === m[y - 1][x - 1]) t += 3; }
  return t + Math.floor(Math.abs(dark * 20 / (n * n) - 10)) * 10;
}
/** Rows of 0 and 1, or null when the text is too long. */
export function qr(text) {
  const bytes = [...new TextEncoder().encode(text)], v = SIZES.findIndex((s, i) => room(s, i + 1) >= bytes.length) + 1; if (!v) return null;
  const n = 17 + 4 * v, m = Array.from({ length: n }, () => Array(n).fill(0)), fixed = Array.from({ length: n }, () => Array(n).fill(0));
  const set = (x, y, on) => { if (x >= 0 && y >= 0 && x < n && y < n) { m[y][x] = +!!on; fixed[y][x] = 1; } };
  for (let i = 0; i < n; i++) { set(6, i, i % 2 === 0); set(i, 6, i % 2 === 0); }
  for (const [cx, cy] of [[3, 3], [n - 4, 3], [3, n - 4]]) for (let y = -4; y <= 4; y++) for (let x = -4; x <= 4; x++) { const d = Math.max(Math.abs(x), Math.abs(y)); set(cx + x, cy + y, d !== 2 && d !== 4); }
  const mids = MIDS[v - 1], last = mids.length - 1;
  mids.forEach((cy, i) => mids.forEach((cx, j) => { if ((i === 0 && j === 0) || (i === 0 && j === last) || (i === last && j === 0)) return; for (let y = -2; y <= 2; y++) for (let x = -2; x <= 2; x++) set(cx + x, cy + y, Math.max(Math.abs(x), Math.abs(y)) !== 1); }));
  const label = (mask) => { // which mask was used, written twice beside the corner marks
    let r = mask; for (let i = 0; i < 10; i++) r = (r << 1) ^ ((r >> 9) * 0x537);
    const b = ((mask << 10) | r) ^ 0x5412, bit = (i) => (b >> i) & 1;
    for (let i = 0; i < 6; i++) set(8, i, bit(i)); set(8, 7, bit(6)); set(8, 8, bit(7)); set(7, 8, bit(8)); for (let i = 9; i < 15; i++) set(14 - i, 8, bit(i));
    for (let i = 0; i < 8; i++) set(n - 1 - i, 8, bit(i)); for (let i = 8; i < 15; i++) set(8, n - 15 + i, bit(i)); set(8, n - 8, 1);
  };
  label(0);
  if (v > 6) { let r = v; for (let i = 0; i < 12; i++) r = (r << 1) ^ ((r >> 11) * 0x1F25); const b = (v << 12) | r; for (let i = 0; i < 18; i++) { const a = n - 11 + i % 3, c = i / 3 | 0; set(a, c, (b >> i) & 1); set(c, a, (b >> i) & 1); } }
  const data = words(bytes, v); let at = 0;
  for (let right = n - 1; right >= 1; right -= 2) { // two columns at a time, up and down, around the upright dotted line
    if (right === 6) right = 5;
    for (let k = 0; k < n; k++) for (let j = 0; j < 2; j++) { const x = right - j, y = ((right + 1) & 2) === 0 ? n - 1 - k : k; if (!fixed[y][x]) { m[y][x] = at < data.length * 8 ? (data[at >> 3] >> (7 - (at & 7))) & 1 : 0; at++; } }
  }
  const flip = (k) => { for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) if (!fixed[y][x] && !MASKS[k](x, y)) m[y][x] ^= 1; };
  let best = 0, least = Infinity; for (let k = 0; k < 8; k++) { flip(k); label(k); const t = trouble(m); if (t < least) { least = t; best = k; } flip(k); }
  flip(best); label(best); return m;
}
/** The same as a picture. It stays dark on white in every look, or cameras do not see it. */
export function qrPicture(text, label) {
  const m = qr(text); if (!m) return null;
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'), n = m.length + 8;
  s.setAttribute('viewBox', `0 0 ${n} ${n}`); s.setAttribute('class', 'qr1'); s.setAttribute('role', 'img'); s.setAttribute('aria-label', label); s.setAttribute('shape-rendering', 'crispEdges');
  const shape = (tag, o) => { const e = document.createElementNS('http://www.w3.org/2000/svg', tag); for (const [k, v] of Object.entries(o)) e.setAttribute(k, v); s.append(e); };
  shape('rect', { width: n, height: n, fill: '#fff' });
  shape('path', { fill: '#000', d: m.flatMap((row, y) => row.map((on, x) => (on ? `M${x + 4} ${y + 4}h1v1h-1z` : ''))).join('') });
  return s;
}
