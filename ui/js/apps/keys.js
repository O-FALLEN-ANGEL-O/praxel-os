// Settings, Keyboard: every shortcut there is, as printed key caps.
import { h, fill, btn, empty } from '../core.js';
import { card } from '../look.js';
import { touchOnly } from './you.js';

export const mac = /Mac|iPhone|iPad/.test(navigator.userAgentData?.platform || navigator.platform || '');
const CAPS = mac ? { Ctrl: 'Control', Mod: 'Command', Alt: 'Option', Enter: 'Return', Backspace: 'Delete', Delete: ['Fn', 'Delete'], PageDown: ['Fn', '↓'], PageUp: ['Fn', '↑'] } : { Mod: 'Ctrl', PageDown: 'Page down', PageUp: 'Page up' };
const SAID = { '←': 'arrow left', '→': 'arrow right', '↑': 'arrow up', '↓': 'arrow down', '?': 'question mark' };
/** "Ctrl Alt L" as caps. A comma stands between two ways to the same thing, a bar between different things. */
export const caps = (text) => h('span', { class: 'caps1' }, text.split(' | ').map((one, n) => [n > 0 && h('i', {}), one.split(', ').map((way, i) => [i > 0 && h('i', {}, 'or'), h('span', {}, way.split(' ').flatMap((k) => CAPS[k] || k).map((k) => h('kbd', { 'aria-label': SAID[k] }, k)))])]));

const KEYS = {
  Everywhere: [['Search apps, files and actions', 'Mod K'], ['All open windows at a glance', 'Ctrl Alt W'], ['Show the desktop', 'Ctrl Alt D'], ['Lock', 'Ctrl Alt L'], ['This list', '?']],
  'The window in front': [['Left half of the screen', 'Ctrl Alt ←'], ['Right half', 'Ctrl Alt →'], ['The whole screen', 'Ctrl Alt ↑'], ['Smaller again, then away', 'Ctrl Alt ↓']],
  Files: [['Open', 'Enter'], ['Choose more than one', 'Space'], ['Choose everything', 'Mod A'], ['Copy, cut, paste', 'Mod C | Mod X | Mod V'], ['Rename', 'F2'], ['Move to the Trash', 'Delete'], ['Up one folder', 'Backspace'], ['Save the text you write', 'Mod S'], ['Leave the text for the buttons', 'Esc']],
  'Menus and pages': [['Close a menu or a dialog', 'Esc'], ['Next page, page before', 'PageDown | PageUp'], ['Among all open windows, close one', 'Delete']],
  'In other apps': [['Terminal: copy what is marked', 'Ctrl Shift C'], ['Terminal: paste', 'Ctrl Shift V'], ['Assistant: send', 'Enter'], ['Assistant: a new line', 'Shift Enter'], ['Calculator: the result', 'Enter'], ['Calculator: start again', 'Esc'], ['Calculator: square root', 'R']],
};
export const keysTab = () => {
  const box = h('div', { class: 'stack' });
  const list = () => fill(box, Object.entries(KEYS).map(([t, l]) => card(t, h('dl', { class: 'keys1' }, l.map(([what, k]) => h('div', { class: 'line' }, h('dt', { class: 'grow' }, what), h('dd', {}, caps(k))))))));
  if (touchOnly()) fill(box, h('section', { class: 'card' }, empty('keyboard', 'No keyboard here', 'This device works by touch. With a keyboard connected, PraxelOS has shortcuts for windows, search and files.', btn('Show them anyway', list)))); else list();
  return box;
};
