// Turns a drawing into an icon of 32 by 32 dots in few colours, as screens of the nineties had them.
const DOTS = 32, known = new Map(), waiting = new Map();
/** The sixteen colours, and the in-between ones that a screen of 256 colours added for skin, wood and paper. */
const PALETTE = ['000000', '800000', '008000', '808000', '000080', '800080', '008080', '808080', 'C0C0C0', 'FF0000', '00FF00', 'FFFF00', '0000FF', 'FF00FF', '00FFFF', 'FFFFFF', 'C04020', 'FFC040', 'FFFFC0', '804020', 'C08040', '4080C0', '80C0C0', '408060'].map((c) => [0, 2, 4].map((i) => parseInt(c.slice(i, i + 2), 16)));
const near = (r, g, b) => { let best = 0, d = 1e9; PALETTE.forEach(([x, y, z], i) => { const e = 2 * (x - r) ** 2 + 4 * (y - g) ** 2 + 3 * (z - b) ** 2; if (e < d) { d = e; best = i; } }); return best; };

async function make(text) {
  const i = new Image(); i.src = `data:image/svg+xml,${encodeURIComponent(text)}`; await i.decode();
  // Drawn larger first: every dot then takes the colour that fills most of it, and no edge turns grey.
  const k = 6, n = DOTS * k, big = document.createElement('canvas'), x = big.getContext('2d', { willReadFrequently: true }); big.width = big.height = n; x.drawImage(i, 0, 0, n, n);
  const from = x.getImageData(0, 0, n, n).data, c = document.createElement('canvas'), seen = new Map(); c.width = c.height = DOTS; const y = c.getContext('2d'), out = y.createImageData(DOTS, DOTS);
  const colour = (p) => { const key = (from[p] << 16) | (from[p + 1] << 8) | from[p + 2]; let v = seen.get(key); if (v === undefined) { v = near(from[p], from[p + 1], from[p + 2]); seen.set(key, v); } return v; };
  for (let v = 0; v < DOTS; v++) for (let u = 0; u < DOTS; u++) {
    const votes = new Uint8Array(PALETTE.length); let solid = 0, most = 0;
    for (let b = 0; b < k; b++) for (let a = 0; a < k; a++) { const p = ((v * k + b) * n + u * k + a) * 4; if (from[p + 3] < 128) continue; solid++; const q = colour(p); if (++votes[q] > votes[most]) most = q; }
    if (solid * 2 >= k * k) out.data.set([...PALETTE[most], 255], (v * DOTS + u) * 4);
  }
  y.putImageData(out, 0, 0); return c.toDataURL();
}
/** Puts the dots in place of the drawing in this element: now if they are known, else as soon as they are. */
export function pixels(e, svg) {
  const own = { a: svg.style.getPropertyValue('--a'), b: svg.style.getPropertyValue('--b') };
  const text = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64" width="192" height="192" color="#1D2529">${svg.innerHTML.replace(/var\(--([ab]),\s*(#\w+)\)/g, (_, k, c) => own[k] || c)}</svg>`;
  const show = (url) => { const i = document.createElement('img'); i.src = url; i.alt = ''; i.className = 'dots'; i.draggable = false; svg.replaceWith(i); };
  if (known.has(text)) return show(known.get(text));
  if (!waiting.has(text)) waiting.set(text, make(text).then((u) => { known.set(text, u); waiting.delete(text); return u; }));
  waiting.get(text).then(show, () => {}); // without it the drawing stays
}
