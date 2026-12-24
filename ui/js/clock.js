// The time and the date in words: for the sign-in page, the home screen and the widgets.
import { h } from './core.js';
import { prefs } from './prefs.js';

const made = new Map();
/** Making a format costs a phone several milliseconds, using it none. The distance to UTC is part of its name, for those who travel. */
export function format(o, lang = []) {
  const k = `${lang} ${new Date().getTimezoneOffset()} ${JSON.stringify(o)}`; let f = made.get(k); if (!f) made.set(k, f = new Intl.DateTimeFormat(lang, o));
  return f;
}
export const clock = () => format({ hour: prefs.clock24 ? '2-digit' : 'numeric', minute: '2-digit', hour12: !prefs.clock24 }).format();
/** The time for large clocks: the digits, and a small am or pm. */
export function bigTime(d = new Date(), timeZone = undefined) {
  const p = format({ timeZone, hour: prefs.clock24 ? '2-digit' : 'numeric', minute: '2-digit', hour12: !prefs.clock24 }).formatToParts(d), half = p.find((x) => x.type === 'dayPeriod');
  return [p.filter((x) => x !== half).map((x) => x.value).join('').trim(), half && h('small', {}, half.value.toLowerCase())];
}
export const longDay = () => format({ weekday: 'long', day: 'numeric', month: 'long' }).format();
