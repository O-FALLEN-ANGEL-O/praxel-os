// The second half of your sign-in. A browser sends the cookie to every port of a server, so to the apps
// installed there too. This half stays with the page at this address, and the server wants both.
const NAME = 'praxel-key';
let key = '';
try { key = localStorage.getItem(NAME) || ''; } catch { /* private mode: it lasts until the page closes */ }
export function setKey(k) { key = k; try { localStorage.setItem(NAME, k); } catch { /* private mode */ } }
/** After signing out. Another tab may have signed in again since, and its key must stay. */
export function dropKey() { try { if (localStorage.getItem(NAME) === key) localStorage.removeItem(NAME); } catch { /* private mode */ } key = ''; }
/** The header for our own requests. Another site cannot send it, whatever its value. */
export const mine = () => ({ 'x-praxel': key || '1' });
/** The address for a picture, a download or a socket, which cannot carry a header. */
export const link = (path) => `/api/${path}${key ? `${path.includes('?') ? '&' : '?'}k=${key}` : ''}`;
