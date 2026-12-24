const $ = (id) => document.getElementById(id), audio = new Audio();
const time = (s) => (Number.isFinite(s) ? `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, '0')}` : '0:00');
const P = { go: '<svg viewBox="0 0 24 24"><path d="M6 4v16l14-8z"/></svg>', stop: '<svg viewBox="0 0 24 24"><path d="M6 5h4v14H6zM14 5h4v14h-4z"/></svg>' };
/** A printed sleeve for an album: two inks and one of six simple pictures, always the same for the same name. */
function sleeve(n) {
  const [a, b, c] = praxel.inks(n), k = [...n].reduce((v, x) => v + x.charCodeAt(0), 0) % 6, w = '#F1E8D6';
  const art = [`<circle cx="30" cy="36" r="18" fill="${w}"/><path d="M0 39h60v3H0zM0 45h60v4H0zM0 52h60v8H0z" fill="${a}"/>`, `<path d="M0 26q7.5-9 15 0t15 0 15 0 15 0v34H0z" fill="${b}"/><path d="M0 40q7.5-9 15 0t15 0 15 0 15 0v20H0z" fill="${w}"/>`, `<circle cx="30" cy="30" r="23" fill="${w}"/><circle cx="30" cy="30" r="15" fill="${b}"/><circle cx="30" cy="30" r="6" fill="${w}"/>`,
    `<path d="M0 60L60 0v18L18 60zM36 60l24-24v14L50 60z" fill="${b}"/><path d="M0 34L34 0h9L0 43z" fill="${w}"/>`, `<path d="M0 60L24 14l24 46z" fill="${w}"/><path d="M24 14l24 46H30z" fill="${b}"/><circle cx="47" cy="14" r="6" fill="${w}"/>`, `<path d="M8 8h20v44H8z" fill="${b}"/><text x="30" y="49" text-anchor="middle" font-family="Barlow Condensed,sans-serif" font-weight="600" font-size="54" fill="${c}">${n.replace(/[^\p{L}\p{N}]/gu, '')[0]?.toUpperCase() || 'S'}</text>`][k];
  return `<svg class="sleeve" viewBox="0 0 60 60" aria-hidden="true"><rect width="60" height="60" fill="${a}"/>${art}</svg>`;
}
/** The record itself: grooves, a light wedge that shows it turning, and a label in the sleeve's ink. */
const lp = (n) => { const [a, b] = praxel.inks(n); return `<svg class="lp" viewBox="0 0 72 72" aria-hidden="true"><circle cx="36" cy="36" r="35.5" fill="#14191B"/><path d="M36 36L62 12A35.5 35.5 0 0 1 69 24zM36 36L10 60A35.5 35.5 0 0 1 3 48z" fill="#343F44"/><g fill="none" stroke="#0A0E10"><circle cx="36" cy="36" r="30"/><circle cx="36" cy="36" r="25"/><circle cx="36" cy="36" r="20"/></g><circle cx="36" cy="36" r="13" fill="${a}"/><path d="M36 23a13 13 0 0 1 0 26z" fill="${b}"/><circle cx="36" cy="36" r="2.2" fill="#F1E8D6"/></svg>`; };
let songs = [], shown = [], cur = null, mix = false, saved = {}, wait;
const name = (p) => p.split('/').pop().replace(/\.[^.]+$/, '').replace(/^\d+[\s._-]+/, '');
const album = (p) => p.split('/').slice(0, -1).join(' / ') || 'Songs';
function draw() {
  const t = $('find').value.toLowerCase(), box = $('list'); box.textContent = '';
  shown = songs.filter((s) => s.toLowerCase().includes(t));
  if (!shown.length) { const e = document.createElement('div'); e.className = 'empty'; const h = document.createElement('h2'), p = document.createElement('p'); h.textContent = songs.length ? 'No song found' : 'No music yet'; p.textContent = songs.length ? 'Try another word.' : 'Put MP3, M4A, FLAC, OGG or WAV files into the folder you chose, with the Files app.'; e.append(h, p); return box.append(e); }
  let last, part, no; const g = document.createElement('div'); g.className = 'grid'; box.append(g);
  for (const s of shown.slice(0, 1500)) {
    if (album(s) !== last) { last = album(s); no = 0; part = document.createElement('section'); part.className = 'album card'; const h = document.createElement('h2'), t = document.createElement('span'); h.innerHTML = sleeve(last); t.textContent = last; h.append(t); part.append(h); g.append(part); }
    const b = document.createElement('button'), i = document.createElement('i'), n = document.createElement('span'); b.className = `song ${s === cur ? 'on' : ''}`; b.dataset.p = s; i.textContent = ++no; n.className = 'cut'; n.textContent = name(s); b.append(i, n); b.onclick = () => play(s); part.append(b);
  }
}
const tell = (a, b) => { const x = document.createElement('b'), y = document.createElement('small'); x.className = y.className = 'cut'; x.textContent = a; y.textContent = b; $('now').replaceChildren(x, y); };
async function play(s, from = 0, start = true) {
  cur = s; $('player').hidden = false; tell(name(s), album(s)); $('disc').innerHTML = sleeve(album(s)) + lp(album(s)); audio.src = praxel.url(s);
  if (from) audio.addEventListener('loadedmetadata', () => { audio.currentTime = from; }, { once: true });
  document.querySelectorAll('.song').forEach((e) => e.classList.toggle('on', e.dataset.p === s));
  if ('mediaSession' in navigator) navigator.mediaSession.metadata = new MediaMetadata({ title: name(s), album: album(s) });
  if (start) try { await audio.play(); } catch (e) { if (e.name !== 'AbortError') tell(name(s), 'This file cannot be played here'); }
  keep();
}
function step(by) { const l = shown.length ? shown : songs; if (!l.length) return; play(mix && by > 0 ? l[Math.floor(Math.random() * l.length)] : l[(l.indexOf(cur) + by + l.length) % l.length]); }
const keep = () => { clearTimeout(wait); wait = setTimeout(() => praxel.save({ song: cur, at: Math.floor(audio.currentTime), mix }).catch(() => {}), 1500); };
const face = () => { const on = !audio.paused; $('play').innerHTML = on ? P.stop : P.go; $('play').setAttribute('aria-label', on ? 'Pause' : 'Play'); $('play').title = on ? 'Pause' : 'Play'; $('player').classList.toggle('on', on); };
praxel.pages($('list'));
$('play').onclick = () => (audio.paused ? audio.play() : audio.pause()); $('next').onclick = () => step(1); $('back').onclick = () => (audio.currentTime > 4 ? (audio.currentTime = 0) : step(-1));
$('mix').onclick = (e) => { mix = !mix; e.currentTarget.setAttribute('aria-pressed', mix); keep(); };
$('seek').oninput = (e) => { if (audio.duration) audio.currentTime = e.target.value / 1000 * audio.duration; };
audio.ontimeupdate = () => { $('at').textContent = time(audio.currentTime); $('len').textContent = time(audio.duration); if (audio.duration) $('seek').value = audio.currentTime / audio.duration * 1000; if (Math.floor(audio.currentTime) % 15 === 0) keep(); };
audio.onplay = audio.onpause = face; audio.onended = () => step(1); $('find').oninput = draw; face();
if ('mediaSession' in navigator) { navigator.mediaSession.setActionHandler('nexttrack', () => step(1)); navigator.mediaSession.setActionHandler('previoustrack', () => step(-1)); }
(async () => {
  try {
    const [l, d] = await Promise.all([praxel.files(), praxel.load().catch(() => null)]); saved = d || {};
    songs = l.files.map((f) => f.path).filter((p) => /\.(mp3|m4a|aac|flac|ogg|oga|opus|wav)$/i.test(p)).sort((a, b) => album(a).localeCompare(album(b), undefined, { numeric: true }) || a.localeCompare(b, undefined, { numeric: true }));
    mix = !!saved.mix; $('mix').setAttribute('aria-pressed', mix); draw(); if (songs.includes(saved.song)) play(saved.song, saved.at, false);
  } catch (e) { $('list').textContent = e.message; }
})();
