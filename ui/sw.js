// Makes PraxelOS installable, and shows one clear page when the server is away.
// It keeps that page and its two typefaces, never anything from your server.
const KEEP = 'away-3', PAGE = '/offline.html', FACES = ['/fonts/barlow-condensed-600.woff2', '/fonts/barlow-500.woff2', '/icon.svg'];
self.addEventListener('install', (e) => {
  // What the page asks the server goes past this worker. That is quicker, and the last words of a page that closes are not lost on the way.
  try { e.addRoutes?.([{ condition: { urlPattern: '/api/*' }, source: 'network' }])?.catch(() => {}); } catch { /* an older browser */ }
  e.waitUntil(caches.open(KEEP).then((c) => c.addAll([PAGE, ...FACES])).then(() => self.skipWaiting()));
});
self.addEventListener('activate', (e) => e.waitUntil(caches.keys().then((l) => Promise.all(l.filter((k) => k !== KEEP).map((k) => caches.delete(k)))).then(() => self.clients.claim())));
const away = async () => (await caches.match(PAGE)) || new Response('Your server is not answering. Try again in a moment.', { status: 503 });
self.addEventListener('fetch', (e) => {
  const u = new URL(e.request.url);
  // 502 and above come from a tunnel or proxy in front of a server that is off. PraxelOS marks its own answers with DENY.
  if (e.request.mode === 'navigate' && u.origin === location.origin) e.respondWith(fetch(e.request).then((r) => (r.status >= 502 && r.headers.get('x-frame-options') !== 'DENY' ? away() : r), away));
  else if (FACES.includes(u.pathname) && u.origin === location.origin) e.respondWith(fetch(e.request).catch(async () => (await caches.match(u.pathname)) || Response.error()));
});
