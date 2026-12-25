// Who is signed in, and the picture of a person.
import { h, api, icon } from './core.js';
import { link } from './key.js';
import { INKS, onto } from './art.js';
import { PEOPLE } from './art/people.js';

/** role: owner, admin or guest. A guest only has the apps that were chosen for them. */
export const me = { id: '', name: '', face: '', role: 'owner', apps: [] };
export async function whoAmI() { Object.assign(me, await api('me')); return me; }
export const guest = () => me.role === 'guest';
const first = (name) => [...(name || '').trim()][0]?.toUpperCase() || icon('user');
/** The paint behind a first letter goes by the name, so it is the same everywhere. Of blue and moss the darker one, or the letter is hard to read. */
const PAINT = [['marigold', 0], ['sea', 1], ['brick', 0], ['pine', 0], ['clay', 0], ['moss', 1], ['sky', 0]];
const inkOf = (name) => { const [k, n] = PAINT[[...(name || '')].reduce((v, x) => v + x.charCodeAt(0), 0) % PAINT.length]; return INKS[k][n]; };
/** A drawn picture, one of their own, or the first letter of the name. `p` has id, name and face, or a picture this device kept. */
export function face(p, cls = '') {
  const c = inkOf(p.name), e = h('span', { class: `face ${cls}`, style: { '--c': c, '--on-c': onto(c) }, 'aria-hidden': 'true' }), drawn = p.face?.startsWith('drawn:') && PEOPLE[p.face.slice(6)];
  if (p.kept) e.append(h('img', { src: p.kept, alt: '' }));
  else if (p.face?.startsWith('own')) e.append(h('img', { src: link(`${p.id && p.id !== me.id ? `people/${p.id}` : 'me'}/picture?v=${p.face.slice(4)}`), alt: '', onerror: () => e.replaceChildren(first(p.name)) }));
  else if (drawn) e.innerHTML = drawn; // from this program
  else e.append(first(p.name));
  return e;
}
