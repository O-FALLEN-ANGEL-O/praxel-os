// The same desktop in several tabs of one browser. They share one sign-in, so they lock together and open together.
const line = 'BroadcastChannel' in globalThis ? new BroadcastChannel('praxel') : null, does = {};
/** Says something to the other tabs. `who` is the person it is about. */
export const tell = (what, who) => line?.postMessage([what, who]);
export const hears = (what, run) => { does[what] = run; };
line?.addEventListener('message', ({ data }) => does[data?.[0]]?.(data[1]));

// When one of them was touched last: a tab that nobody uses must not lock the one somebody is working in.
const NAME = 'praxel-seen'; let seen = Date.now(), noted = 0;
export function touched() { seen = Date.now(); if (seen - noted < 5000) return; noted = seen; try { localStorage.setItem(NAME, seen); } catch { /* private mode: this tab only knows about itself */ } }
/** How long nobody has touched any of them, in milliseconds. */
export function quiet() { let last = seen; try { last = Math.max(last, +localStorage.getItem(NAME) || 0); } catch { /* the same */ } return Date.now() - last; }
