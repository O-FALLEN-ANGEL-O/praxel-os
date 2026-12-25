// Settings, People: who may come in, and what they may do here.
import { h, fill, api, btn, ib, load, dialog, confirm, ask, menu, toast, oops, copyText, empty, note, tile, agoLong } from '../core.js';
import { S } from '../shell.js';
import { prefs } from '../prefs.js';
import { me, face } from '../me.js';
import { ROLES, goTo } from './you.js';

/** 256 words that are easy to say and to spell. */
const WORDS = 'acorn almond amber anchor anvil apple apron arrow atlas attic autumn badge bagel bakery balcony bamboo banjo barley basil basket beacon beaver bench berry bicycle birch biscuit blanket blossom bottle boulder breeze bridge bronze bucket button cabin cactus camel candle canoe canvas carpet carrot castle cedar cello cherry chimney cinnamon circle clover cobalt coconut comet compass copper cotton cricket crystal curtain daisy desert dinner dolphin donkey drum eagle easel echo elbow ember engine falcon feather fennel fiddle forest fossil fountain galaxy garden garlic ginger giraffe glacier glove goose granite grape guitar hammer harvest hazel hedge helmet honey hornet island ivory jacket jasmine jelly jigsaw jungle kettle kitchen ladder lagoon lantern lemon lentil lettuce library lilac linen lizard lobster magnet mango maple marble market meadow melon mirror mitten monkey mosaic mountain muffin mustard napkin needle nickel nutmeg oasis ocean olive onion orange orbit orchard otter oyster paddle palace panda paper parrot parsley pasta peanut pebble pelican pencil penguin pepper piano pickle picnic pigeon pillow planet pocket pony poppy potato prairie puddle pumpkin puzzle quartz quilt rabbit radish raven ribbon river robin rocket rosemary saddle saffron salmon sandal saturn scarf seagull sesame shadow shovel silver sketch sparrow spider spinach sponge spoon squirrel statue storm sugar summer sunset swan table tango teapot temple thimble thunder ticket tiger timber toast tomato tractor trumpet tulip tunnel turtle umbrella valley vanilla velvet violet violin wagon walnut water whistle willow window winter wizard yellow zebra zipper bonnet cloud coral cookie domino fern igloo kayak locket notebook oatmeal postcard quiver raisin sailor snowman sunflower'.split(' ');
/** A first password for the phone: four words and a number, by the dice of the browser. */
export function sayable() { const l = new Set(), roll = () => crypto.getRandomValues(new Uint32Array(1))[0]; while (l.size < 4) l.add(WORDS[roll() % WORDS.length]); return `${[...l].join('-')}-${10 + roll() % 90}`; }

const MAY = {
  guest: ['Guest', 'Only the apps you choose, with a desktop of their own.'],
  admin: ['Administrator', 'Everything you can do, also the terminal and all files. Choose this only for someone you would hand the server to.'],
};
/** When the dialog that asked is closed. Before that nothing outside it takes the keyboard. */
const after = (fn) => setTimeout(fn);
/** Installed apps with their icons, to tick. `on` holds the ids and is changed in place. */
function appTicks(on, name) {
  const l = S.apps.slice().sort((a, b) => a.name.localeCompare(b.name));
  if (!l.length) return note(`No apps are installed yet, so ${name} starts with an empty desktop. Choose apps here once there are some.`);
  return h('fieldset', { class: 'plain1' }, h('legend', {}, `Apps ${name} may open`), h('div', { class: 'grid apps1' }, l.map((a) => h('label', { class: 'app1' }, h('input', { type: 'checkbox', class: 'tick', name: 'apps', value: a.id, checked: on.has(a.id), onchange: (e) => { on[e.target.checked ? 'add' : 'delete'](a.id); } }), tile({ id: `app-${a.id}`, name: a.name, icon: a.icon, colors: a.colors, like: a.like, docker: a }), h('span', {}, a.name)))));
}
const roles = (value, pick) => h('fieldset', { class: 'plain1' }, h('legend', {}, 'What they may do'), h('div', { class: 'stack may1' }, Object.entries(MAY).map(([k, [t, text]]) => h('label', { class: 'may2' }, h('input', { type: 'radio', name: 'role', value: k, checked: k === value, onchange: () => pick(k) }), h('span', {}, h('b', {}, t), h('small', {}, text))))));
/** The first password: one is suggested, any other will do. It is not a secret of theirs yet, so it can be read. */
function firstPass(name) {
  const i = h('input', { id: 'first-pass', name: 'first-pass', type: 'text', value: sayable(), required: true, minlength: 12, autocomplete: 'off', autocapitalize: 'none', autocorrect: 'off', spellcheck: 'false', 'aria-describedby': 'first-help', class: 'pass1' });
  return { input: i, el: h('div', { class: 'field first1' }, h('label', { for: 'first-pass' }, 'First password'), i, ib('refresh-cw', 'Suggest another one', () => { i.value = sayable(); }), ib('copy', 'Copy the password', () => copyText(i.value)), h('small', { id: 'first-help' }, `Easy to say on the phone. ${name} chooses one of their own at the first sign-in.`)) };
}

const local = () => ['localhost', '127.0.0.1', '[::1]'].includes(location.hostname);
/** How they get in. The only time the first password can be seen. */
function invitation(p, pass, done) {
  const text = `Your way into ${prefs.name}\n\nOpen ${location.origin}\nName: ${p.name}\nFirst password: ${pass}\n\nYou choose a password of your own when you sign in.`;
  const row = (k, v, cls = '') => h('div', {}, h('dt', {}, k), h('dd', { class: `pickall ${cls}` }, v));
  dialog({ title: `${p.name} can come in now`, cancel: false, hold: true, onclose: done, body: [h('div', { class: 'invite1', 'data-whole': true }, face(p), h('dl', {}, row('Address', location.origin), row('Name', p.name), row('First password', pass, 'pass1'))),
    h('p', { class: 'muted small under1' }, 'Give this to them now. The password is not shown again.'), local() && note('This address only works on the computer you are using. First steps shows how other devices reach this server.', 'warn')],
  actions: [{ label: 'Done', run: (d) => d.close() }, { label: 'Copy the invitation', main: true, run: () => { copyText(text, 'Copied. Send it to them'); return false; } }] }).querySelector('.main-act').focus();
}

/** Adding somebody in two steps: who they are and what they may do, then their apps and the first password. */
function add(people, done) {
  const v = { role: 'guest', apps: new Set() }, box = h('div'); let step = 0, pass, made;
  const name = h('input', { id: 'new-name', name: 'new-name', required: true, maxlength: 40, autocomplete: 'off', autofocus: true, enterkeyhint: 'next', oninput: () => name.setCustomValidity('') });
  const who = () => name.value.trim().replace(/\s+/g, ' ');
  const first = [h('div', { class: 'field' }, h('label', { for: 'new-name' }, 'Name'), name), me.role === 'owner' ? roles(v.role, (k) => { v.role = k; }) : h('p', { class: 'muted' }, `They come as a guest: ${MAY.guest[1].toLowerCase()} Only the owner can add administrators.`)];
  /** The first password is shown whatever happened to this dialog before the server had answered. */
  const told = () => { const p = made; made = null; if (p) invitation(p, pass.input.value, () => done(p.id)); };
  const d = dialog({ title: 'Add a person', wide: true, body: box, onclose: told, actions: [{ label: 'Back', run: () => go(0) }, { label: 'Next', main: true, run: async () => {
    if (!step) {
      if (!who()) { name.setCustomValidity('Give this person a name'); name.reportValidity(); return false; }
      if (people.some((p) => p.name.toLowerCase() === who().toLowerCase())) { name.setCustomValidity('Somebody here has that name already'); name.reportValidity(); return false; }
      go(1); return false;
    }
    made = await api('people', { body: { name: who(), role: v.role, apps: v.role === 'guest' ? [...v.apps] : [], password: pass.input.value } }); if (!d.open) told();
  } }] });
  const [back, next] = [d.querySelector('.acts .btn:not(.plain):not(.main-act)'), d.querySelector('.main-act')], title = d.querySelector('h1'); title.tabIndex = -1;
  const go = (n) => {
    step = n; back.hidden = !n; next.textContent = n ? 'Add this person' : 'Next'; title.textContent = n ? `${who()}, ${MAY[v.role][0].toLowerCase()}` : 'Add a person';
    if (n) { const was = pass?.input.value; pass = firstPass(who()); if (was) pass.input.value = was; }
    fill(box, n ? [v.role === 'guest' && appTicks(v.apps, who()), pass.el] : first); (n ? title : name).focus();
  };
  go(0);
}

function apps(p, done, more) {
  const on = new Set(p.apps);
  dialog({ title: more ? `Make ${p.name} a guest` : `Apps for ${p.name}`, wide: true, body: [more && h('p', { class: 'muted', style: { 'margin-bottom': '12px' } }, 'The terminal, the files and all settings of the server are closed to them then. Only what you tick here stays.'), appTicks(on, p.name)], actions: [{ label: more ? 'Make a guest' : 'Save', main: true, run: async () => { await api(`people/${p.id}`, { body: { ...more, apps: [...on] } }); after(() => done(p.id)); } }] });
}
function newPass(p, done) {
  const f = firstPass(p.name), told = () => { const x = n; n = null; if (x) invitation(x, f.input.value, () => done(p.id)); }; let n;
  const d = dialog({ title: `New first password for ${p.name}`, onclose: told, body: [h('p', { class: 'muted', style: { 'margin-bottom': '12px' } }, 'Their old one stops working at once, and their devices are signed out. Their code and passkeys go too, in case a phone was lost.'), f.el], actions: [{ label: 'Set this password', main: true, run: async () => { n = await api(`people/${p.id}`, { body: { password: f.input.value } }); if (!d.open) told(); } }] });
}
/** What can be done with a person. Administrators are the owner's business. */
function actions(p, at, people, done) {
  const set = (body, said) => async () => { await api(`people/${p.id}`, { body }); if (said) toast(said); after(() => done(p.id)); }, owner = me.role === 'owner', admin = p.role === 'admin';
  menu([
    !admin && { label: 'Choose their apps', icon: 'layout-grid', run: () => apps(p, done) },
    owner && (admin ? { label: 'Make them a guest', icon: 'user', run: () => apps(p, done, { role: 'guest' }) } : { label: 'Make them an administrator', icon: 'shield', run: () => confirm(`Make ${p.name} an administrator?`, `${p.name} can then do everything you can do, also in the terminal and with all files. Choose this only for someone you would hand the server to.`, 'Make administrator', set({ role: 'admin' }, `${p.name} is an administrator now`), 'primary') }),
    { label: 'Change the name', icon: 'pencil', run: () => ask(`Change the name of ${p.name}`, 'Name', p.name, async (n) => set({ name: n })()) }, null,
    { label: 'New first password', icon: 'key-round', run: () => newPass(p, done) },
    p.blocked ? { label: 'Unlock the account', icon: 'lock', run: () => set({ blocked: false }, `${p.name} can sign in again`)().catch(oops) } : { label: 'Lock the account', icon: 'lock', run: () => confirm(`Lock the account of ${p.name}?`, 'All their devices are signed out, and nobody gets in with this name until you unlock it. Nothing is deleted.', 'Lock the account', set({ blocked: true })) }, null,
    { label: `Remove ${p.name}`, icon: 'trash-2', danger: true, run: () => confirm(`Remove ${p.name}?`, 'Their settings, their pictures and their signed-in devices are deleted for good. Apps and files on the server stay as they are.', 'Remove', async () => { await api(`people/${p.id}`, { method: 'DELETE' }); toast(`${p.name} is removed`); after(done); }) },
  ], at);
}

const seen = (p) => (p.id === me.id ? 'here now' : !p.seen ? 'never signed in' : Date.now() / 1000 - p.seen < 180 ? 'here now' : `last here ${agoLong(p.seen)}`);
const many = (n, one) => `${n}\u00a0${one}${n === 1 ? '' : 's'}`;
export const peopleTab = () => {
  const box = h('div', { class: 'stack' });
  const draw = ({ people }) => {
    const plus = () => add(people, done), can = (p) => p.role !== 'owner' && p.id !== me.id && (me.role === 'owner' || p.role === 'guest');
    if (people.length < 2) return h('section', { class: 'card' }, empty('people', 'Only you so far', 'Somebody else wants to see the photos or the films? Give them a way in of their own, and your password stays yours.', btn('Add a person', plus, { icon: 'plus', kind: 'primary' })));
    const row = (p) => h('li', { class: 'person1', 'data-id': p.id }, face(p), h('div', { class: 'grow' }, h('h3', { class: 'wrap1' }, p.name || 'The owner', p.id === me.id && h('small', {}, 'you')),
      h('p', {}, `${ROLES[p.role]}${p.role === 'guest' ? `, ${p.apps.length ? many(p.apps.length, 'app') : 'no apps yet'}` : ''}. ${seen(p)[0].toUpperCase()}${seen(p).slice(1)}${p.devices ? `, on\u00a0${many(p.devices, 'device')}` : ''}.`), p.fresh && h('span', { class: 'chip warn' }, 'Has to choose a password')),
    p.blocked && h('span', { class: 'stamp bad' }, 'Locked'),
    can(p) && ib('ellipsis', `What to do with ${p.name}`, (e) => actions(p, e.currentTarget, people, done)));
    return h('section', { class: 'card' }, h('div', { class: 'head2' }, h('h2', {}, 'People'), btn('Add a person', plus, { icon: 'plus' })), h('p', { class: 'muted' }, 'Everybody here has a desktop and settings of their own.'), h('ul', { class: 'people1' }, people.map(row)));
  };
  /** After a change the list is made again, and the keyboard goes back to the person it was about. */
  const done = async (id) => { await load(box, () => api('people'), draw); setTimeout(() => goTo(box.querySelector(`[data-id="${id}"] .ib`) || box.querySelector('.btn'))); };
  load(box, () => api('people'), draw);
  return box;
};
