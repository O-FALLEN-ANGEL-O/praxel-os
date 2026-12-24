// Reads EPUB (a zip of web pages), CBZ (a zip of pictures), text and Markdown, all in the browser.
const top_ = document.getElementById('top'), main = document.getElementById('main');
let books = [], state = { at: {}, size: 18 }, wait, book = null, urls = [], eye;
const el = (t, p = {}, ...k) => { const e = Object.assign(document.createElement(t), p); e.append(...k.filter((x) => x != null)); return e; };
const name = (p) => p.split('/').pop().replace(/\.[^.]+$/, '').replace(/_/g, ' ');
const keep = () => { clearTimeout(wait); wait = setTimeout(() => praxel.save(state).catch(() => {}), 800); };
/** The parts of the zip format books use: the list at the end, stored and deflated entries. */
async function unzip(buf) {
  const v = new DataView(buf); let e = buf.byteLength - 22; while (e >= 0 && v.getUint32(e, true) !== 0x06054b50) e--;
  if (e < 0) throw new Error('This file is damaged');
  const files = new Map(); let p = v.getUint32(e + 16, true);
  for (let i = v.getUint16(e + 10, true); i > 0 && v.getUint32(p, true) === 0x02014b50; i--) {
    const n = v.getUint16(p + 28, true); files.set(new TextDecoder().decode(new Uint8Array(buf, p + 46, n)), { how: v.getUint16(p + 10, true), size: v.getUint32(p + 20, true), at: v.getUint32(p + 42, true) });
    p += 46 + n + v.getUint16(p + 30, true) + v.getUint16(p + 32, true);
  }
  const read = async (path) => { const f = files.get(path); if (!f) return null; const s = f.at + 30 + v.getUint16(f.at + 26, true) + v.getUint16(f.at + 28, true), raw = new Uint8Array(buf, s, f.size); return f.how === 0 ? raw : new Uint8Array(await new Response(new Blob([raw]).stream().pipeThrough(new DecompressionStream('deflate-raw'))).arrayBuffer()); };
  return { names: [...files.keys()], read, text: async (n) => { const b = await read(n); return b && new TextDecoder().decode(b); } };
}
const path = (base, rel) => { const o = base.split('/').slice(0, -1); for (const x of decodeURIComponent(rel.split('#')[0]).split('/')) if (x === '..') o.pop(); else if (x && x !== '.') o.push(x); return o.join('/'); };
const blob = (bytes, type) => { const u = URL.createObjectURL(new Blob([bytes], { type })); urls.push(u); return u; };
const TYPE = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml' };
const typeOf = (n) => TYPE[n.split('.').pop().toLowerCase()];
/** Only plain book markup survives: no scripts, styles, forms or frames. */
const OK = new Set('P H1 H2 H3 H4 H5 H6 EM I B STRONG U S SMALL SUB SUP BR HR UL OL LI DL DT DD BLOCKQUOTE PRE CODE TABLE THEAD TBODY TR TD TH FIGURE FIGCAPTION SPAN DIV SECTION ARTICLE A IMG'.split(' '));
async function clean(node, base, zip) {
  const out = document.createDocumentFragment();
  for (const n of node.childNodes) {
    if (n.nodeType === 3) { out.append(n.nodeValue); continue; }
    if (n.nodeType !== 1) continue;
    const t = n.localName.toUpperCase();
    if (['SCRIPT', 'STYLE', 'HEAD', 'IFRAME', 'OBJECT', 'EMBED', 'FORM'].includes(t)) continue;
    if (t === 'IMG' || t === 'IMAGE') { const src = n.getAttribute('src') || n.getAttribute('xlink:href') || n.getAttribute('href'); if (src && typeOf(src)) { const b = await zip.read(path(base, src)); if (b) out.append(el('img', { src: blob(b, typeOf(src)), alt: n.getAttribute('alt') || '' })); } continue; }
    const kids = await clean(n, base, zip); if (OK.has(t)) { const e = document.createElement(t); e.append(kids); out.append(e); } else out.append(kids);
  }
  return out;
}
async function load(p) {
  const r = await fetch(praxel.url(p)); if (!r.ok) throw new Error('The book could not be opened');
  if (/\.(txt|md)$/i.test(p)) { const t = (await r.text()).split(/\n{2,}/), parts = []; for (let i = 0; i < t.length; i += 120) parts.push(t.slice(i, i + 120)); return { count: Math.max(1, parts.length), title: (i) => `Part ${i + 1}`, draw: async (i) => (parts[i] || []).map((x) => el('p', { textContent: x, style: 'white-space:pre-wrap' })) }; }
  const zip = await unzip(await r.arrayBuffer());
  if (/\.cbz$/i.test(p)) { const l = zip.names.filter(typeOf).sort((a, b) => a.localeCompare(b, undefined, { numeric: true })); return { count: l.length, title: (i) => `Page ${i + 1}`, draw: async (i) => [el('img', { src: blob(await zip.read(l[i]), typeOf(l[i])), alt: `Page ${i + 1}` })] }; }
  const xml = (t) => new DOMParser().parseFromString(t, 'application/xml'), box = xml(await zip.text('META-INF/container.xml') || '');
  const opf = box.getElementsByTagName('rootfile')[0]?.getAttribute('full-path'); if (!opf) throw new Error('This is not a readable EPUB');
  const doc = xml(await zip.text(opf)), items = Object.fromEntries([...doc.getElementsByTagNameNS('*', 'item')].map((x) => [x.getAttribute('id'), x]));
  const spine = [...doc.getElementsByTagNameNS('*', 'itemref')].map((x) => items[x.getAttribute('idref')]).filter(Boolean).map((x) => path(opf, x.getAttribute('href')));
  if (!spine.length) throw new Error('This book has no pages');
  const names = {}, toc = Object.values(items).find((x) => /ncx/.test(x.getAttribute('media-type')) || /\bnav\b/.test(x.getAttribute('properties') || ''));
  if (toc) { const tp = path(opf, toc.getAttribute('href')), td = xml(await zip.text(tp) || ''); for (const a of [...td.getElementsByTagNameNS('*', 'a')]) if (a.getAttribute('href')) names[path(tp, a.getAttribute('href'))] ??= a.textContent.trim(); for (const a of [...td.getElementsByTagNameNS('*', 'navPoint')]) { const c = a.getElementsByTagNameNS('*', 'content')[0]; if (c) names[path(tp, c.getAttribute('src'))] ??= a.getElementsByTagNameNS('*', 'text')[0]?.textContent.trim(); } }
  return { count: spine.length, title: (i) => names[spine[i]] || `Part ${i + 1}`, draw: async (i) => { const d = new DOMParser().parseFromString(await zip.text(spine[i]) || '', 'text/html'); return [await clean(d.body, spine[i], zip)]; } };
}
async function open(p) {
  main.textContent = 'Opening';
  try { book = await load(p); } catch (e) { main.textContent = ''; main.append(el('div', { className: 'empty' }, el('h2', { textContent: 'Could not open this book' }), el('p', { textContent: e.message }), el('p', {}, el('button', { className: 'btn', textContent: 'Back to my books', onclick: shelf })))); return; }
  const text = el('article', { id: 'text' }); let i = Math.min(state.at[p]?.i || 0, book.count - 1);
  const pick = el('select', { onchange: () => go(+pick.value) }, ...Array.from({ length: book.count }, (_, n) => el('option', { value: n, textContent: book.title(n) }))); pick.setAttribute('aria-label', 'Chapter'); pick.hidden = book.count < 2;
  const size = (by) => { state.size = Math.max(13, Math.min(30, state.size + by)); text.style.setProperty('--size', `${state.size}px`); keep(); if (text.isConnected) again(); }; size(0);
  const less = el('button', { className: 'btn', textContent: 'A-', onclick: () => size(-1) }), more = el('button', { className: 'btn', textContent: 'A+', onclick: () => size(1) }); less.setAttribute('aria-label', 'Smaller text'); more.setAttribute('aria-label', 'Larger text');
  const go = async (n, part = 0) => {
    if (n < 0 || n >= book.count) return; i = n; pick.value = n; urls.splice(0).forEach((u) => URL.revokeObjectURL(u));
    text.textContent = ''; text.append(...await book.draw(n)); await Promise.all([...text.querySelectorAll('img')].map((x) => x.decode().catch(() => {})));
    set(Math.round(part * (total() - 1)));
  };
  // The text flows into columns as tall as the screen, so a chapter is read page by page.
  let pg = 0; const wide = () => text.clientWidth + 40, total = () => Math.max(1, Math.round((text.scrollWidth + 40) / wide()));
  const where = el('span', { className: 'muted' }), prev = el('button', { className: 'btn', textContent: 'Previous', onclick: () => turn(-1) }), next = el('button', { className: 'btn main', textContent: 'Next', onclick: () => turn(1) });
  const set = (n) => { const t = total(); pg = Math.max(0, Math.min(n, t - 1)); text.scrollLeft = pg * wide(); where.textContent = `${pg + 1} of ${t}`; prev.disabled = !pg && !i; next.disabled = pg === t - 1 && i === book.count - 1; state.at[p] = { i, of: book.count, part: t > 1 ? pg / (t - 1) : 0 }; keep(); };
  const turn = (by) => { if (pg + by < 0) go(i - 1, 1); else if (pg + by >= total()) go(i + 1); else set(pg + by); };
  const again = () => { const x = state.at[p]?.part || 0; set(Math.round(x * (total() - 1))); };
  top_.textContent = ''; top_.append(el('button', { className: 'btn', textContent: 'Books', onclick: shelf }), el('b', { className: 'cut', textContent: name(p) }), less, more, pick);
  main.textContent = ''; main.className = 'reading'; main.append(text, el('nav', {}, prev, where, next));
  let x0 = null, w0 = 0, t0 = 0; main.ontouchstart = (e) => { x0 = e.touches[0].clientX; }; main.ontouchend = (e) => { const d = e.changedTouches[0].clientX - x0; if (Math.abs(d) > 48) turn(d < 0 ? 1 : -1); };
  main.onwheel = (e) => { if (Date.now() - t0 > 380 && Math.abs(e.deltaY) > 4) { t0 = Date.now(); turn(e.deltaY > 0 ? 1 : -1); } };
  eye?.disconnect(); eye = new ResizeObserver(() => { const k = `${text.clientWidth}x${text.clientHeight}`; if (w0 && k !== w0) again(); w0 = k; }); eye.observe(text);
  document.onkeydown = (e) => { if (e.target.matches('select')) return; if (['ArrowRight', 'PageDown', ' '].includes(e.key) && !e.target.matches('button')) turn(1); if (['ArrowLeft', 'PageUp'].includes(e.key)) turn(-1); };
  await go(i, state.at[p]?.part || 0);
}
function shelf() {
  main.ontouchstart = main.ontouchend = main.onwheel = document.onkeydown = null; eye?.disconnect(); main.className = ''; top_.textContent = ''; const f = el('input', { type: 'search', placeholder: 'Find a book' }); f.setAttribute('aria-label', 'Find a book'); top_.append(f);
  const draw = () => { main.textContent = ''; const l = books.filter((b) => b.toLowerCase().includes(f.value.toLowerCase())); if (!l.length) return main.append(el('div', { className: 'empty' }, el('h2', { textContent: books.length ? 'No book found' : 'No books yet' }), el('p', { textContent: 'Put EPUB, CBZ, TXT or MD files into the folder you chose, with the Files app.' })));
    const shelf_ = el('div', { className: 'shelf grid' }); main.append(shelf_);
    for (const b of l) {
      const s = state.at[b], done = s ? Math.min(1, (s.i + s.part) / s.of) : 0, cover = el('span', { className: 'cover' }, el('b', { textContent: name(b) }), el('i', { textContent: b.split('.').pop().toUpperCase() }), s ? el('u') : null);
      praxel.inks(name(b)).forEach((c, i) => cover.style.setProperty(['--a', '--b', '--c'][i], c)); cover.style.setProperty('--v', done);
      shelf_.append(el('button', { className: 'book', onclick: () => open(b) }, cover, el('small', { className: 'muted', textContent: s ? done > .985 ? 'Finished' : `${Math.round(done * 100)}% read` : 'Not opened yet' })));
    } };
  f.oninput = draw; draw();
}
praxel.pages(main, { units: () => (main.className.includes('reading') ? null : [...main.querySelectorAll('.book,.empty')]) });
(async () => { try { const [l, d] = await Promise.all([praxel.files(), praxel.load().catch(() => null)]); if (d?.at) state = { ...state, ...d }; books = l.files.map((f) => f.path).filter((p) => /\.(epub|cbz|txt|md)$/i.test(p)).sort((a, b) => a.localeCompare(b)); shelf(); } catch (e) { main.textContent = e.message; } })();
