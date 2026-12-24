// Runs before the first paint, so the page never flashes in the wrong colours.
(() => {
  try {
    const r = document.documentElement, l = JSON.parse(localStorage.getItem('praxel-look') || 'null'), w = JSON.parse(localStorage.getItem('praxel-wall') || 'null');
    const t = l?.theme && l.theme !== 'auto' ? l.theme : l?.classic || matchMedia('(prefers-color-scheme:light)').matches ? 'paper' : 'slate';
    r.dataset.theme = t; if (l?.os) r.dataset.os = l.os; for (const [k, v] of Object.entries(l?.vars || {})) r.style.setProperty(k, v);
    if (l?.large && l.large !== 1) { r.style.zoom = l.large; r.style.setProperty('--z', l.large); }
    if (w) { r.dataset.wall = w[1]; r.dataset.sky = w[2] || w[1]; r.style.setProperty('--wall-ink', w[0]); }
  } catch { /* first visit, or storage is off */ }
})();
