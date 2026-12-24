// Everything behind the door: the desktop and its apps.
import { start as open, launch } from './shell.js';
import { firstLook as looks } from './look.js';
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
/** The desktop with what the server said about it so far. */
export async function start(given) { await open(given); arrived(); }
/** On a new server: how it should look, and then what to do first. */
export function firstLook() { prefs.steps.on = true; save(); looks(() => launch('start')); }
