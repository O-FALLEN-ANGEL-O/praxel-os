// Runs before the first paint, so the page never flashes in the wrong colours.
(() => {
  // The first question goes to the server together with the first files, not after the last of them. main.js waits for the answer.
  let key = ''; try { key = localStorage.getItem('praxel-key'); } catch { /* storage is off */ }
  self.first = fetch('/api/public', { headers: { 'x-praxel': key || '1' } }).then((r) => (r.ok ? r.json() : null), () => null);
  try {
    const r = document.documentElement, l = JSON.parse(localStorage.getItem('praxel-look') || 'null'), w = JSON.parse(localStorage.getItem('praxel-wall') || 'null');
    const t = l?.theme && l.theme !== 'auto' ? l.theme : l?.classic || matchMedia('(prefers-color-scheme:light)').matches ? 'paper' : 'slate';
    r.dataset.theme = t; if (l?.os) r.dataset.os = l.os; for (const [k, v] of Object.entries(l?.vars || {})) r.style.setProperty(k, v);
    if (l?.large && l.large !== 1) { r.style.zoom = l.large; r.style.setProperty('--z', l.large); }
    if (w) { r.dataset.wall = w[1]; r.dataset.sky = w[2] || w[1]; r.style.setProperty('--wall-ink', w[0]); }
    if (sessionStorage.getItem('praxel-scene')) r.dataset.scene = 'on'; // it goes on with the scene from before the restart (stage.js)
  } catch { /* first visit, or storage is off */ }
})();
