// PraxelOS add-on kit. Load it first: <script src="sdk.js"></script>
(() => {
  const at = location.pathname.replace(/[^/]*$/, '');
  const go = async (path, body) => {
    // Plain text keeps the request simple: the frame has no origin of its own.
    const r = await fetch(`${at}~/${path}`, body === undefined ? {} : { method: 'POST', body });
    if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error || `Error ${r.status}`);
    return r;
  };
  const INKS = [['#C24A32', '#8F3222', '#FBF6EA'], ['#23607E', '#17465D', '#FBF6EA'], ['#E3A136', '#B87A22', '#1D2529'], ['#2C5648', '#1F3F34', '#FBF6EA'], ['#EBB99A', '#C98F6E', '#1D2529'], ['#43525A', '#2F3B41', '#FBF6EA'], ['#8DB9C6', '#64939F', '#1D2529'], ['#D9855B', '#AF6240', '#1D2529']];
  window.praxel = {
    /** Every file in the folder you were given: { folder, files: [{ path, size, when }] } */
    files: (path = '') => go(`files?path=${encodeURIComponent(path)}`).then((r) => r.json()),
    /** An address for <audio>, <video>, <img> or fetch. */
    url: (path) => `${at}~/raw?path=${encodeURIComponent(path)}`,
    /** Your own saved data, up to 2 MB of JSON. */
    load: () => go('data').then((r) => r.json()),
    save: (data) => go('data', JSON.stringify(data)),
    /** Makes a list or a page of cards fit the screen: what does not fit goes on further pages. */
    pages: async (box, opts) => (await import(new URL('pages.js', location.href).href)).fit(box, opts),
    notify: (text) => go('notify', text),
    /** Printing inks for a name, always the same ones: [colour, its shade, text on it]. For covers, sleeves and labels. */
    inks: (name) => INKS[[...name].reduce((n, c) => (n * 31 + c.charCodeAt(0)) >>> 0, 5) % INKS.length],
    /** Calls handle() in your WASM file with text or bytes. */
    call: async (input) => new Uint8Array(await (await go('call', input)).arrayBuffer()),
  };
  // The desktop sends its colours, typeface and corners, so add-ons match the theme and the look you chose.
  addEventListener('message', (e) => {
    if (e.source !== parent || !e.data?.theme) return;
    for (const [k, v] of Object.entries(e.data.theme)) document.documentElement.style.setProperty(k, v);
    document.documentElement.style.colorScheme = e.data.light ? 'light' : 'dark'; document.documentElement.dataset.theme = e.data.name || '';
    if (e.data.os) document.documentElement.dataset.os = e.data.os; else delete document.documentElement.dataset.os;
  });
  // Somebody is here: the desktop does not lock itself while you are busy in an add-on.
  let said = 0; const here = () => { if (Date.now() - said < 5000) return; said = Date.now(); parent.postMessage({ praxel: 'here' }, '*'); };
  for (const n of ['pointerdown', 'keydown']) addEventListener(n, here, true);
  parent.postMessage({ praxel: 'ready' }, '*');
})();
