const $ = (id) => document.getElementById(id), VID = /\.(mp4|m4v|webm|mov|mkv)$/i, PIC = /\.(jpe?g|png|webp|gif|avif)$/i;
let all = [], kind = 'v', list = [], cur, seen = {}, wait, opener;
const name = (p) => p.split('/').pop().replace(/\.[^.]+$/, '').replace(/[._]+/g, ' ');
const keep = () => { clearTimeout(wait); wait = setTimeout(() => praxel.save({ seen }).catch(() => {}), 1200); };
/** The real picture for a video: its own frame a few seconds in, read only while the page it is on is open. */
const peek = new IntersectionObserver((l) => l.forEach(({ target: e, isIntersecting }) => {
  const old = e.querySelector('video'); if (!isIntersecting) { if (old) { old.removeAttribute('src'); old.load(); old.remove(); } return; } if (old) return;
  const v = document.createElement('video'); Object.assign(v, { muted: true, playsInline: true, preload: 'metadata', tabIndex: -1 }); v.setAttribute('aria-hidden', 'true'); v.hidden = true;
  v.onloadedmetadata = () => { v.currentTime = Math.min(8, v.duration / 4 || 0); }; v.onseeked = () => { v.hidden = false; }; v.onerror = () => v.remove(); v.src = praxel.url(e.dataset.v); e.prepend(v);
}));
function draw() {
  const t = $('find').value.toLowerCase(), box = $('list'); peek.disconnect(); box.textContent = ''; $('v').setAttribute('aria-pressed', kind === 'v'); $('p').setAttribute('aria-pressed', kind === 'p');
  list = all.filter((f) => (kind === 'v' ? VID : PIC).test(f) && f.toLowerCase().includes(t));
  if (!list.length) { const e = document.createElement('div'), h = document.createElement('h2'), p = document.createElement('p'); e.className = 'empty'; h.textContent = t ? 'Nothing by that name' : kind === 'v' ? 'No videos yet' : 'No photos yet'; p.textContent = t ? 'Try fewer letters.' : `Put ${kind === 'v' ? 'videos' : 'photos'} into the folder you chose, with the Files app.${kind === 'v' ? ' MP4 and WebM play in every browser, other kinds may not.' : ''}`; e.append(h, p); return box.append(e); }
  const g = document.createElement('div'); g.className = 'grid';
  for (const f of list.slice(0, 600)) {
    const b = document.createElement('button'), pic = document.createElement('span'), n = document.createElement('div'), s = document.createElement('small'); b.className = 'it'; pic.className = `pic ${kind === 'p' ? 'print' : 'film'}`; n.className = 'cut'; n.textContent = name(f); b.dataset.f = f;
    if (kind === 'p') { const i = new Image(); i.loading = 'lazy'; i.alt = ''; i.src = praxel.url(f); pic.append(i); } else { pic.style.setProperty('--ink', praxel.inks(name(f))[0]); pic.dataset.v = f; peek.observe(pic); pic.innerHTML = '<svg viewBox="0 0 44 44" aria-hidden="true"><circle cx="22" cy="22" r="20" fill="#F1E8D6" stroke="#14191B" stroke-width="2"/><path d="M17 13v18l15-9z" fill="#14191B"/></svg>'; const w = seen[f]; if (w) { const i = document.createElement('i'); i.style.width = `${w.done ? 100 : w.part * 100}%`; pic.append(i); s.textContent = w.done ? 'Watched' : `${Math.round(w.part * 100)}% watched`; } }
    b.append(pic, n, s); b.onclick = () => { opener = f; open(f); }; g.append(b);
  }
  box.append(g);
}
function open(f) {
  cur = f; $('view').hidden = false; $('title').textContent = name(f); const st = $('stage'); st.textContent = '';
  if (PIC.test(f)) { const i = new Image(); i.src = praxel.url(f); i.alt = name(f); st.append(i); } else {
    const v = document.createElement('video'); v.controls = true; v.autoplay = true; v.playsInline = true; v.src = praxel.url(f);
    v.onloadedmetadata = () => { const w = seen[f]; if (w && !w.done) v.currentTime = w.part * v.duration; };
    v.ontimeupdate = () => { if (v.duration) { const part = v.currentTime / v.duration; seen[f] = part > .95 ? { done: true } : { part }; keep(); } };
    v.onerror = () => { st.textContent = 'This browser cannot play that kind of video. Download it from Files instead.'; }; st.append(v);
  }
  $('close').focus();
}
const step = (by) => open(list[(list.indexOf(cur) + by + list.length) % list.length]);
const close = () => { $('stage').textContent = ''; $('view').hidden = true; draw(); [...document.querySelectorAll('.it')].find((e) => e.dataset.f === opener)?.focus(); };
$('close').onclick = close; $('next').onclick = () => step(1); $('prev').onclick = () => step(-1); $('find').oninput = draw; $('v').onclick = () => { kind = 'v'; draw(); }; $('p').onclick = () => { kind = 'p'; draw(); };
praxel.pages($('list'));
addEventListener('keydown', (e) => { if ($('view').hidden) return; if (e.key === 'Escape') close(); if (PIC.test(cur) && e.key === 'ArrowRight') step(1); if (PIC.test(cur) && e.key === 'ArrowLeft') step(-1); });
(async () => { try { const [l, d] = await Promise.all([praxel.files(), praxel.load().catch(() => null)]); seen = d?.seen || {}; all = l.files.map((f) => f.path).sort((a, b) => a.localeCompare(b, undefined, { numeric: true })); if (!all.some((f) => VID.test(f)) && all.some((f) => PIC.test(f))) kind = 'p'; draw(); } catch (e) { $('list').textContent = e.message; } })();
