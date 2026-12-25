// Everything behind the door: the desktop and its apps.
import { start as open, launch } from './shell.js';
import { prefs, save } from './prefs.js';
import { arrived } from './apps/start.js';
import './apps/monitor.js';
import './apps/files.js';
import './apps/terminal.js';
import './apps/store.js';
import './apps/system.js';
import './apps/more.js';
import './apps/ai.js';
import './apps/settings.js';
import './apps/calc.js';
/** The desktop with what the server said about it so far. */
export async function start(given) { await open(given); arrived(); }
/** On a new server: what to do first. How it should look was chosen on the way in (js/welcome.js). */
export function firstLook() { prefs.steps.on = true; save(); launch('start'); }
