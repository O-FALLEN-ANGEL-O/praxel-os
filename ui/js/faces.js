// What each widget shows, and the faces it can wear.
// A face is [name, draw(widget, element, sample), sizes]. draw returns new content, or undefined when it has changed its own.
// `on` names the news that redraws a widget: clock, metrics, alerts, fleet, sites, jobs, note, todo, or all.
import { h, fill, icon, tile, thing, api, q, btn, ib, bytes, dur, ago, field, confirm, toast, oops, link } from './core.js';
import { prefs, store } from './prefs.js';
import { S, launch, alertRow, bigTime, spotlight, catalogue, jobStarted } from './shell.js';
import { pickPicture, sendPicture } from './look.js';
import { configure, drawWidgets, sizes } from './widgets.js';
import { format } from './clock.js';

const NS = 'http://www.w3.org/2000/svg';
const el = (t, a, ...k) => { const e = document.createElementNS(NS, t); for (const [n, v] of Object.entries(a || {})) if (v != null) e.setAttribute(n, v); e.append(...k.flat(4).filter((x) => x != null && x !== false)); return e; };
const pct = (v) => `${Math.round(v || 0)}%`, clamp = (v, a = 0, b = 100) => Math.min(b, Math.max(a, v || 0));
const wait = (t = 'Measuring') => h('p', { class: 'muted' }, t);
const todo = (text, label, run, ic = 'plus') => h('div', { class: 'ask1' }, h('p', { class: 'muted' }, text), btn(label, run, { icon: ic }));
/** The line at the top: a small icon and a name, both the owner's to change or drop. */
const head = (w, name, ...right) => h('h3', { class: 'wt' }, w.icon !== 'none' && KINDS[w.kind].thing && tile({ pack: 'objects', thing: KINDS[w.kind].thing, ...w.icon }), h('span', { class: 'grow cut' }, w.title || name), right);
/** How many rows of this height fit under the title. */
/** The size a widget has, or will have while it is not on the page yet. */
const wide = (e) => (sizes.get(e)?.[0] ?? e.clientWidth) || e.wide || 156, high = (e) => (sizes.get(e)?.[1] ?? e.clientHeight) || e.high || 156;
const fingers = matchMedia('(pointer:coarse)'); // rows are taller on a touch screen
const room = (e, line = 29, top = 48) => Math.max(1, Math.floor(fingers.matches ? (high(e) - top + 4) / Math.max(line, 37) : (high(e) - top) / line));
const lamp = (kind) => h('i', { class: `lamp ${kind}`, 'aria-hidden': 'true' });
const line = (kind, name, text, run) => h(run ? 'button' : 'div', { type: run ? 'button' : null, class: 'wl', onclick: run }, kind != null && lamp(kind), h('span', { class: 'grow cut' }, name), text && h('span', { class: 'num muted cut' }, text));
const list = (e, l, pairs) => { const two = pairs && wide(e) > 300 && l.length > room(e); return h('div', { class: `wls ${two ? 'two' : ''}` }, l.slice(0, room(e) * (two ? 2 : 1))); };

/** Fetch once, then again after `mins`. Shared by every widget that asks for the same thing. */
const kept = new Map();
function get(path, mins, on, sample) {
  const k = kept.get(path); if (sample && !k?.v) return { v: sample };
  if (!k || (Date.now() - k.t > mins * 60000 && !k.busy)) {
    const n = { ...k, t: Date.now(), busy: true }; kept.set(path, n);
    api(path).then((v) => { n.v = v; n.e = null; }, (e) => { n.e = e; }).finally(() => { n.busy = false; drawWidgets(on); });
    return n;
  }
  return k;
}

// ---- Shared with the apps ----
export function meter(label, v, text) {
  return h('div', { class: 'meter' }, h('span', { class: 'cut' }, label), h('span', { class: 'num muted' }, text), h('div', { class: `track ${v >= 90 ? 'hot' : ''}` }, h('i', { style: { '--v': clamp(v) / 100 } })));
}
/** A small line without axes: the numbers beside it carry the values. */
export function spark(values, cls = '', max) {
  const top = Math.max(max || 0, ...values, 1), n = Math.max(1, values.length - 1);
  return el('svg', { viewBox: '0 0 100 30', preserveAspectRatio: 'none', class: `spark ${cls}`, 'aria-hidden': 'true' }, el('polyline', { points: values.map((v, i) => `${(i / n * 100).toFixed(1)},${(29 - (v || 0) / top * 27).toFixed(1)}`).join(' ') }));
}
export const placeName = (p) => (p === '_settings' ? 'PraxelOS settings' : p.startsWith('_database-') ? `Database ${p.slice(10)}` : p.startsWith('_folder-') ? `Folder ${p.slice(8)}` : S.apps.find((a) => a.id === p)?.name || p);

// ---- Clocks ----
const placeOf = (z) => z.split('/').pop().replace(/_/g, ' ');
const parts = (z) => { const p = Object.fromEntries(format({ hour: '2-digit', minute: '2-digit', second: '2-digit', hour12: false, timeZone: z || undefined }, 'en-GB').formatToParts(new Date()).map((x) => [x.type, +x.value])); return { h: p.hour % 24, m: p.minute, s: p.second }; };
const dayOf = (z, o = { weekday: 'long', day: 'numeric', month: 'long' }) => format({ ...o, timeZone: z || undefined }).format();
const time = (z) => h('time', { class: 'num' }, bigTime(new Date(), z));
function clockFace({ h: H, m, s }, bare) {
  const tick = (i) => { const a = i * 6 * Math.PI / 180, big = i % 5 === 0, r = big ? 35.5 : 39.5, x = Math.sin(a), y = -Math.cos(a); return el('path', { class: big ? 'k' : 'k thin', d: `M${(50 + x * r).toFixed(2)} ${(50 + y * r).toFixed(2)}L${(50 + x * 42.6).toFixed(2)} ${(50 + y * 42.6).toFixed(2)}` }); };
  const hand = (d, deg, cls) => el('g', { transform: `rotate(${deg.toFixed(1)} 50 50)` }, el('path', { d, class: cls }));
  return el('svg', { viewBox: '0 0 100 100', class: 'dial', 'aria-hidden': 'true' }, el('circle', { cx: 51.6, cy: 51.8, r: 46.6, class: 'shade' }), el('circle', { cx: 50, cy: 50, r: 46.6, class: 'rim' }), el('circle', { cx: 50, cy: 50, r: 43.8, class: 'plate' }), el('path', { d: 'M22 77A39 39 0 0 0 84 31A43.8 43.8 0 0 1 22 83.6z', class: 'dusk' }),
    Array.from({ length: 60 }, (_, i) => (bare && i % 5 ? null : tick(i))), !bare && [[12, 50, 28.6], [3, 73.6, 54], [6, 50, 80], [9, 26.4, 54]].map(([n, x, y]) => el('text', { x, y, 'text-anchor': 'middle', class: 'no' }, String(n))),
    hand('M47.6 57L46.9 26.4L50 22L53.1 26.4L52.4 57z', (H % 12) * 30 + m / 2, 'hand'), hand('M48.2 59L47.9 13.6L50 9.6L52.1 13.6L51.8 59z', m * 6, 'hand'), !bare && el('g', { class: 'second', style: `animation-delay:-${s}s` }, el('path', { d: 'M49.4 63L49.5 12L50.5 12L50.6 63z' })), el('circle', { cx: 50, cy: 50, r: bare ? 3.6 : 3, class: 'pin' }));
}
const HOURS = ['twelve', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven'], PAST = ['', 'five past', 'ten past', 'quarter past', 'twenty past', 'twenty-five past', 'half past', 'twenty-five to', 'twenty to', 'quarter to', 'ten to', 'five to'];
function inWords({ h: H, m }) { const f = Math.round(m / 5) % 12, on = (H + (m > 32 ? 1 : 0)) % 12; return f ? [PAST[f], HOURS[on]] : [HOURS[on], "o'clock"]; }

// ---- The machine ----
const memPct = (m) => m.mem.used * 100 / (m.mem.total || 1);
const SHOW = [['', 'All three'], ['cpu', 'Processor'], ['mem', 'Memory'], ['disk', 'Disk']];
function vitals(w, one) {
  const m = S.metrics; if (!m) return null; const d = m.disks?.[0];
  const all = [{ id: 'cpu', name: 'Processor', v: m.now?.cpu, sub: `load ${(m.load?.[0] ?? 0).toFixed(1)}` }, { id: 'mem', name: 'Memory', v: memPct(m), sub: `${bytes(m.mem.used)} of ${bytes(m.mem.total)}` }, d && { id: 'disk', name: 'Disk', v: d.pct, sub: `${bytes(d.free)} free` }].filter(Boolean);
  const pick = w.show || (one ? 'cpu' : ''); return pick ? all.filter((x) => x.id === pick) : all;
}
/** An instrument with a needle. The red end of the scale starts at 85. */
export function gauge({ name, v, sub, text }) {
  const at = (p, r) => { const a = (150 + 2.4 * p) * Math.PI / 180; return `${(50 + Math.cos(a) * r).toFixed(2)} ${(50 + Math.sin(a) * r).toFixed(2)}`; };
  const n = el('g', { class: 'needle', style: `--v:${clamp(v)}` }, el('path', { d: 'M46.4 56L49.2 15.4L50.8 15.4L53.6 56z' })), b = el('text', { x: 50, y: 82, 'text-anchor': 'middle', class: 'no v' }, text ?? pct(v)), s = h('span', { class: 'muted num cut' }, sub);
  const e = h('div', { class: 'gauge', role: 'img', 'aria-label': `${name} ${text ?? pct(v)}` }, el('svg', { viewBox: '0 0 100 94', 'aria-hidden': 'true' }, el('circle', { cx: 51.4, cy: 51.6, r: 47, class: 'shade' }), el('circle', { cx: 50, cy: 50, r: 47, class: 'rim' }), el('circle', { cx: 50, cy: 50, r: 44, class: 'plate' }), el('path', { d: 'M20 78A39 39 0 0 0 85 31A44 44 0 0 1 20 82z', class: 'dusk' }),
    el('path', { class: 'red', d: `M${at(85, 37)}A37 37 0 0 1 ${at(100, 37)}` }), Array.from({ length: 21 }, (_, i) => el('path', { class: i % 2 ? 'k thin' : 'k', d: `M${at(i * 5, i % 2 ? 37 : 34.6)}L${at(i * 5, 40)}` })), [0, 50, 100].map((p) => { const [x, y] = at(p, 27).split(' '); return el('text', { x, y: +y + (p === 50 ? 5 : 2), 'text-anchor': 'middle', class: 'no s' }, String(p)); }), b, n, el('circle', { cx: 50, cy: 50, r: 5.4, class: 'pin' }), el('circle', { cx: 48.8, cy: 48.6, r: 1.7, class: 'gleam' })), h('div', { class: 'under cut' }, name), s);
  e.set = (x) => { n.style.setProperty('--v', clamp(x.v)); b.textContent = x.text ?? pct(x.v); s.textContent = x.sub; e.setAttribute('aria-label', `${name} ${x.text ?? pct(x.v)}`); }; return e;
}
/** Keep the instrument and only move its needle. */
function keep(e, l) { const old = [...e.querySelectorAll('.gauge')]; if (!old.length || old.length !== l.length) return false; old.forEach((g, i) => g.set(l[i])); return true; }
const lamps = ({ v }) => h('span', { class: 'lamps', 'aria-hidden': 'true' }, Array.from({ length: 12 }, (_, i) => h('i', { class: `${i < Math.round(clamp(v) / 100 * 12) ? 'on' : ''} ${i > 9 ? 'r' : i > 7 ? 'y' : ''}` })));
function traffic(l) { // what comes in above the line, what goes out below, on one scale
  const top = Math.max(1, ...l.flatMap((x) => [x?.rx || 0, x?.tx || 0])), n = 45, off = n - l.length;
  return el('svg', { viewBox: `0 0 ${n * 4} 60`, preserveAspectRatio: 'none', class: 'traffic', 'aria-hidden': 'true' }, l.map((x, i) => { const a = Math.max(.6, (x?.rx || 0) / top * 28), b = Math.max(.6, (x?.tx || 0) / top * 28), at = (i + off) * 4; return [el('rect', { x: at + .5, y: 29.4 - a, width: 3, height: a, class: 's1' }), el('rect', { x: at + .5, y: 30.6, width: 3, height: b, class: 's2' })]; }));
}
export const diskName = (d) => { const n = d.mount.split('/').pop(); return n ? n[0].toUpperCase() + n.slice(1) : 'Main disk'; };
const RATE = (n, k) => `${bytes(n?.[k] || 0)}/s`;

// ---- Weather ----
const SKY = (c, day = 1) => (c === 0 ? [day ? 'sun' : 'moon', 'Clear'] : c <= 2 ? ['partly', 'Some cloud'] : c === 3 ? ['cloud', 'Cloudy'] : c <= 48 ? ['fog', 'Fog'] : c <= 57 ? ['rain', 'Drizzle'] : c <= 67 || (c >= 80 && c <= 82) ? ['rain', 'Rain'] : c <= 77 || c === 85 || c === 86 ? ['snow', 'Snow'] : ['storm', 'Thunderstorm']);
const deg = (v) => `${Math.round(prefs.fahrenheit ? v * 9 / 5 + 32 : v)}°`;
const SUNNY = () => ({ current: { temperature_2m: 24, apparent_temperature: 25, weather_code: 2, is_day: 1, wind_speed_10m: 11 }, daily: { time: [0, 1, 2, 3, 4, 5, 6].map((i) => new Date(Date.now() + i * 864e5).toLocaleDateString('sv')), weather_code: [2, 0, 61, 3, 95, 1, 0], temperature_2m_max: [27, 29, 23, 24, 22, 26, 28], temperature_2m_min: [18, 19, 17, 16, 16, 17, 18] } });
/** The numbers are Open-Meteo's (CC BY 4.0), which asks for a link right next to them. */
const credit = () => h('a', { class: 'credit', href: 'https://open-meteo.com/', target: '_blank', rel: 'noopener', 'aria-label': 'Weather data by Open-Meteo.com' }, 'Open-Meteo.com');
function weather(w, sample, draw) {
  const c = w.city || prefs.city; if (!c && !sample) return [head(w, 'Weather'), todo('Which town should it show?', 'Choose a town', () => configure(w))];
  const r = c ? get(`weather?${q({ lat: c.lat, lon: c.lon })}`, 20, 'clock', sample && SUNNY()) : { v: SUNNY() };
  return r.v ? draw(r.v, c?.name || 'Your town') : [head(w, c.name), wait(r.e ? r.e.message : 'Looking outside')];
}
async function findTown(v, show, box, text) {
  const r = await api(`weather?${q({ q: text })}`);
  fill(box, (r.results || []).map((c) => btn(`${c.name}, ${[c.admin1, c.country].filter(Boolean).join(', ')}`, () => { v.city = { name: c.name, lat: c.latitude, lon: c.longitude }; prefs.city ||= v.city; fill(box, h('p', {}, `Shows ${c.name}.`)); show(); })), !r.results?.length && h('p', { class: 'muted' }, 'No place with that name'));
}

// ---- Calendar ----
const firstDay = () => { try { const l = new Intl.Locale(navigator.language); return (l.getWeekInfo?.() || l.weekInfo).firstDay % 7; } catch { return 1; } };
function month(w, e) { return sheet(e.at, (at) => { e.at = at; drawWidgets('clock'); }); }
/** One month. `turn` gets the month to show next. */
export function sheet(now, turn) {
  const t = new Date(), at = now || { y: t.getFullYear(), m: t.getMonth() }, first = new Date(at.y, at.m, 1), start = firstDay(), skip = (first.getDay() - start + 7) % 7, days = new Date(at.y, at.m + 1, 0).getDate();
  const go = (by) => { const d = new Date(at.y, at.m + by, 1); turn({ y: d.getFullYear(), m: d.getMonth() }); };
  return [h('div', { class: 'wt cal-h' }, h('h3', { class: 'grow cut' }, first.toLocaleDateString([], { month: 'long', year: 'numeric' })), ib('chevron-left', 'Month before', () => go(-1)), ib('chevron-right', 'Next month', () => go(1))),
    h('div', { class: 'cal num' }, Array.from({ length: 7 }, (_, i) => h('span', { class: 'muted' }, new Date(2023, 0, 1 + start + i).toLocaleDateString([], { weekday: 'narrow' }))), Array.from({ length: skip }, () => h('i')), Array.from({ length: days }, (_, i) => { const is = i + 1 === t.getDate() && at.m === t.getMonth() && at.y === t.getFullYear(); return h('span', { class: `${is ? 'today' : ''} ${(skip + i + start) % 7 === 0 ? 'sun' : ''}`, 'aria-current': is ? 'date' : null }, String(i + 1)); }))];
}
function week() {
  const t = new Date(), back = (t.getDay() - firstDay() + 7) % 7;
  return h('div', { class: 'week num' }, Array.from({ length: 7 }, (_, i) => { const d = new Date(t.getFullYear(), t.getMonth(), t.getDate() - back + i); return h('div', { class: i === back ? 'today' : '', 'aria-current': i === back ? 'date' : null }, h('span', {}, d.toLocaleDateString([], { weekday: 'short' })), h('b', {}, String(d.getDate()))); }));
}

const running = (a) => a.state === 'running' || a.state === 'partial';
const appLine = (a) => line(a.state === 'running' ? 'on' : a.state === 'stopped' ? 'off' : 'warn', a.name, a.state === 'running' ? '' : a.state === 'stopped' ? 'stopped' : 'partly up', () => launch('store', { app: a.id }));
function flick(a, e) {
  const on = running(a), go = async () => { try { jobStarted(await api(`apps/${a.id}`, { body: { action: on ? 'stop' : 'start' } })); toast(on ? `Stopping ${a.name}` : `Starting ${a.name}`); } catch (x) { oops(x); drawWidgets('apps'); } };
  if (on) { e.target.checked = true; confirm(`Stop ${a.name}?`, 'Nobody can use it until you start it again. Its data stays.', 'Stop it', go); } else go();
}
const EXAMPLE = [{ id: 'nextcloud', name: 'Nextcloud', state: 'running' }, { id: 'jellyfin', name: 'Jellyfin', state: 'running' }, { id: 'gitea', name: 'Gitea', state: 'stopped' }, { id: 'vaultwarden', name: 'Vaultwarden', state: 'running' }];
const apps = (sample) => (S.apps.length || !sample ? S.apps : EXAMPLE);
const storeButton = () => todo('No apps yet.', 'Open the App Store', () => launch('store'), 'store');
/** Days until a date, from today's midnight. */
const daysTo = (d) => { const t = new Date(); return Math.round((new Date(`${d}T00:00`) - new Date(t.getFullYear(), t.getMonth(), t.getDate())) / 864e5); };
const nextYear = () => `${new Date().getFullYear() + 1}-01-01`;
const FAVOURITES = ['files', 'terminal', 'monitor', 'store', 'backups', 'network', 'ai', 'settings'];

const HEADLINES = ['Night trains return to the coast line', 'City library opens its map room', 'A longer summer for the ferry'].map((title) => ({ title, link: '#' }));

export const KINDS = {
  clock: { name: 'Clock', about: 'Here or anywhere else', thing: null, on: 'clock', panel: 'bare', sizes: ['m', 's', 'chip', 'strip', 'l'], faces: {
    numerals: ['Numerals', (w) => h('div', { class: 'numerals' }, time(w.zone), h('span', { class: 'cut' }, w.title || (w.zone ? `${placeOf(w.zone)}, ${dayOf(w.zone, { weekday: 'long' })}` : dayOf())))],
    dial: ['Station', (w) => h('div', { class: 'station' }, clockFace(parts(w.zone)), h('div', { class: 'beside' }, h('b', {}, dayOf(w.zone, { weekday: 'long' })), h('span', {}, dayOf(w.zone, { day: 'numeric', month: 'long' })), w.zone && h('span', { class: 'muted' }, placeOf(w.zone)))), ['s', 'l', 'm']],
    flip: ['Flip cards', (w) => { const p = parts(w.zone), H = prefs.clock24 ? p.h : p.h % 12 || 12; return h('div', { class: 'flip', role: 'img', 'aria-label': `${H}:${String(p.m).padStart(2, '0')}` }, h('b', { class: 'num' }, prefs.clock24 ? String(H).padStart(2, '0') : String(H)), h('b', { class: 'num' }, String(p.m).padStart(2, '0')), !prefs.clock24 && h('small', {}, p.h < 12 ? 'am' : 'pm')); }, ['m', 's', 'chip', 'l']],
    words: ['Words', (w) => h('div', { class: 'words' }, inWords(parts(w.zone)).map((x) => h('span', {}, x))), ['m', 's', 'l', 'strip']],
  } },
  calendar: { name: 'Calendar', about: 'A page to tear off, a month or a week', thing: 'calendar', on: 'clock', sizes: ['s', 'l', 'm'], faces: {
    tear: ['Tear-off', () => h('div', { class: 'tear' }, h('span', { class: 'band' }, dayOf(null, { weekday: 'long' })), h('b', { class: 'num' }, String(new Date().getDate())), h('span', {}, dayOf(null, { month: 'long' }))), ['s', 'l', 'mini']],
    month: ['Month', month, ['l', 'm', 's']],
    week: ['Week', week, ['m', 'strip']],
  } },
  weather: { name: 'Weather', about: 'Now, or the days ahead', thing: 'partly', on: 'clock', sizes: ['m', 's', 'l', 'chip'], faces: {
    now: ['Now', (w, e, x) => weather(w, x, (d, name) => { const [pic, word] = SKY(d.current.weather_code, d.current.is_day); return [h('div', { class: 'sky' }, thing(pic), h('b', { class: 'num' }, deg(d.current.temperature_2m)), h('div', { class: 'say' }, h('strong', { class: 'cut' }, w.title || name), h('span', {}, word), h('span', { class: 'muted num' }, `Feels like ${deg(d.current.apparent_temperature)}`), h('span', { class: 'muted num' }, `High ${deg(d.daily.temperature_2m_max[0])}, low ${deg(d.daily.temperature_2m_min[0])}`))), credit()]; })],
    days: ['Days ahead', (w, e, x) => weather(w, x, (d, name) => [head(w, name, w.size === 'm' && credit(), h('span', { class: 'num' }, deg(d.current.temperature_2m))), h('div', { class: 'days num' }, d.daily.time.slice(0, w.size === 's' ? 3 : 5).map((t, i) => h('div', {}, h('span', { class: 'muted' }, i ? new Date(`${t}T12:00`).toLocaleDateString([], { weekday: 'short' }) : 'Today'), thing(SKY(d.daily.weather_code[i])[0]), h('b', {}, deg(d.daily.temperature_2m_max[i])), h('span', { class: 'muted' }, deg(d.daily.temperature_2m_min[i]))))), w.size !== 'm' && credit()]), ['m', 'l', 's']],
  } },
  health: { name: 'Server health', about: 'Processor, memory and disk', thing: 'monitor', on: 'metrics', panel: 'enamel', sizes: ['m', 's', 'l'], faces: {
    needles: ['Needles', (w, e) => { const l = vitals(w, w.size === 's'); if (!l) return wait(); return keep(e, l) ? undefined : h('button', { type: 'button', class: `needles n${l.length}`, 'aria-label': 'Open Monitor', onclick: () => launch('monitor') }, l.map(gauge)); }],
    bars: ['Bars', (w) => { const l = vitals(w); return [head(w, S.info.hostname || 'This server'), l ? h('div', { class: 'meters' }, l.map((x) => meter(x.name, x.v, w.size === 's' ? pct(x.v) : x.sub))) : wait()]; }],
    lamps: ['Lamps', (w) => { const l = vitals(w); return [head(w, S.info.hostname || 'This server'), l ? h('div', { class: 'ladder' }, l.map((x) => [h('span', { class: 'cut' }, x.name), lamps(x), h('b', { class: 'num' }, pct(x.v))])) : wait()]; }, ['m', 'l']],
    tape: ['Till roll', (w) => { const l = vitals(w); if (!l) return wait(); const m = S.metrics, two = (a, b) => h('div', {}, h('span', {}, a), h('i'), h('span', {}, b)); return h('div', { class: 'tape' }, h('b', {}, S.info.hostname || 'This server'), l.map((x) => two(x.name, pct(x.v))), w.size !== 's' && [two('Load', String(m.load?.[0] ?? 0)), two('Down', RATE(m.now, 'rx')), two('Up', RATE(m.now, 'tx')), two('Running', dur(m.uptime))]); }, ['s', 't']],
    numbers: ['Figures', (w) => { const l = vitals(w, ['s', 'chip', 'mini'].includes(w.size)); return l ? h('div', { class: 'figures' }, l.map((x) => h('div', {}, h('b', { class: 'num' }, pct(x.v)), h('span', { class: 'cut' }, x.name)))) : wait(); }, ['strip', 'm', 's', 'chip', 'mini']],
  } },
  uptime: { name: 'Days without a restart', about: 'A counter with turning wheels', thing: null, on: 'metrics', panel: 'slate', sizes: ['chip', 'm', 's'], faces: { wheels: ['Counter', (w, e, x) => { const up = S.metrics?.uptime ?? (x ? 41 * 86400 : null); if (up == null) return wait(); const chip = w.size === 'chip', d = String(Math.floor(up / 86400)).padStart(chip ? 2 : 4, '0'); return h('div', { class: 'wheels', role: 'img', 'aria-label': `${+d} days without a restart` }, h('div', {}, [...d].map((n) => h('b', { class: 'num' }, n))), h('span', { class: 'cut' }, w.title || (chip ? `day${+d === 1 ? '' : 's'} up` : +d === 1 ? 'day without a restart' : 'days without a restart'))); }] } },
  network: { name: 'Network', about: 'What comes in and what goes out', thing: 'network', on: 'metrics', panel: 'slate', sizes: ['m', 'l', 's'], faces: {
    chart: ['Chart', (w) => { const n = S.metrics?.now; return [head(w, 'Network'), n ? [h('div', { class: 'duo' }, h('span', { class: 'key', style: { '--c': 'var(--series-1)' } }, 'In'), h('b', { class: 'num' }, RATE(n, 'rx')), h('span', { class: 'key', style: { '--c': 'var(--series-2)' } }, 'Out'), h('b', { class: 'num' }, RATE(n, 'tx'))), traffic(S.net)] : wait()]; }, ['m', 'l']],
    numbers: ['Figures', (w) => { const n = S.metrics?.now; return n ? h('div', { class: 'figures' }, [['Coming in', 'rx'], ['Going out', 'tx']].map(([t, k]) => h('div', {}, h('b', { class: 'num' }, RATE(n, k)), h('span', { class: 'cut' }, t)))) : wait(); }, ['strip', 'm', 's']],
  } },
  storage: { name: 'Storage', about: 'How full each disk is', thing: 'disk', on: 'metrics', sizes: ['m', 's', 'l'], faces: {
    tanks: ['Tanks', (w, e) => { const d = S.metrics?.disks; if (!d) return wait(); return [head(w, 'Storage'), h('div', { class: 'tanks' }, (wide(e) < 200 ? [...d].sort((a, b) => b.pct - a.pct) : d).slice(0, Math.max(1, Math.floor(wide(e) / 132))).map((x) => h('div', { class: `tank ${x.pct >= 90 ? 'hot' : ''}`, role: 'img', 'aria-label': `${diskName(x)}, ${pct(x.pct)} full` }, h('i', { style: { '--v': clamp(x.pct) / 100 } }), h('div', {}, h('b', { class: 'cut' }, diskName(x)), h('span', { class: 'num' }, `${bytes(x.free)} free`)))))]; }],
    bars: ['Bars', (w, e) => { const d = S.metrics?.disks; return [head(w, 'Storage'), d ? h('div', { class: 'meters' }, d.slice(0, room(e, 36)).map((x) => meter(diskName(x), x.pct, `${bytes(x.free)} free`))) : wait()]; }],
  } },
  plate: { name: 'Rating plate', about: 'What this machine is', thing: null, on: 'metrics', panel: 'enamel', ink: '#46545B', sizes: ['m', 'l'], faces: { plate: ['Plate', (w) => {
    const i = S.info, m = S.metrics, o = i.oracle; if (!i.hostname) return wait('Reading the label');
    const r = [['Model', o?.shape || i.cpu || i.arch], ['System', i.os], ['Cores', `${i.cores}, ${i.arch}`], ['Memory', m && bytes(m.mem.total)], ['Place', o?.region], ['Address', i.ips?.[0]]].filter(([, v]) => v);
    return h('div', { class: 'rating' }, h('b', {}, w.title || i.hostname), h('dl', {}, r.slice(0, w.size === 'm' ? 4 : 6).map(([a, b]) => h('div', {}, h('dt', {}, a), h('dd', { class: 'cut' }, String(b))))));
  }] } },
  busy: { name: 'Busiest programs', about: 'What keeps the processor working', thing: 'services', on: 'clock', sizes: ['m', 'l', 't'], faces: { list: ['List', (w, e, x) => { const p = get('processes', .4, 'clock', x && [{ name: 'postgres', cpu: 3.1 }, { name: 'node', cpu: 2.4 }, { name: 'jellyfin', cpu: 1.7 }, { name: 'dockerd', cpu: .6 }]).v; return [head(w, 'Busiest programs'), p ? list(e, p.slice(0, 12).map((v) => line(null, v.name, `${v.cpu}%`, () => launch('monitor')))) : wait()]; }] } },
  attention: { name: 'Needs attention', about: 'Problems on all your servers', thing: 'bell', on: 'alerts', sizes: ['m', 'l', 's'], faces: { list: ['List', (w, e) => {
    const l = S.alerts, n = Math.max(1, Math.floor((high(e) - 45) / (fingers.matches ? 44 : 42))); if (!l.length) return h('div', { class: 'calm' }, thing('done'), h('div', {}, h('b', {}, 'Nothing needs you'), h('span', { class: 'muted' }, 'No problem found on your servers')));
    return w.size === 's' ? h('button', { type: 'button', class: 'count', onclick: () => launch(l[0].open) }, h('b', { class: 'num' }, String(l.length)), h('span', {}, l.length === 1 ? 'thing needs you' : 'things need you')) : [head(w, 'Needs attention', l.length > n && h('span', { class: 'num muted' }, `${l.length} in all`)), h('div', { class: 'stack' }, l.slice(0, n).map(alertRow))];
  }] } },
  apps: { name: 'Apps', about: 'What is running and what is not', thing: 'containers', on: 'apps', sizes: ['m', 'l', 's', 't'], faces: {
    list: ['List', (w, e, x) => { const a = apps(x); return a.length ? [head(w, 'Apps', h('span', { class: 'num muted' }, `${a.filter(running).length} on`)), list(e, a.map(appLine), true)] : [head(w, 'Apps'), storeButton()]; }],
    switches: ['Switches', (w, e, x) => { const a = apps(x), two = wide(e) > 300; return a.length ? [head(w, 'Apps'), h('div', { class: `wls ${two ? 'two' : ''}` }, a.slice(0, room(e, 36) * (two ? 2 : 1)).map((v) => h('label', { class: 'wl' }, h('span', { class: 'grow cut' }, v.name), h('input', { type: 'checkbox', role: 'switch', checked: running(v), onchange: (c) => flick(v, c) }))))] : [head(w, 'Apps'), storeButton()]; }, ['m', 'l', 't']],
  } },
  launcher: { name: 'Shortcuts', about: 'The icons you choose, together', thing: 'launcher', on: 'apps', sizes: ['m', 'strip', 's', 'l', 't'], faces: { icons: ['Icons', (w, e) => {
    const all = catalogue(), W = wide(e), H = high(e), tall = w.names && H > 90 ? 78 : 62, n = Math.max(1, Math.floor((W - 14) / 74)) * Math.max(1, Math.floor((H - 8) / tall));
    return h('div', { class: `quick ${w.names ? 'named' : ''}` }, (w.apps?.length ? w.apps : FAVOURITES).map((id) => all.find((a) => a.id === id)).filter(Boolean).slice(0, n).map((a) => h('button', { type: 'button', title: a.name, 'aria-label': a.name, onclick: () => launch(a.id) }, tile(a), w.names && h('span', { class: 'cut' }, a.name))));
  }] } },
  servers: { name: 'Servers', about: 'All your servers side by side', thing: 'servers', on: 'fleet', sizes: ['m', 'l', 't'], faces: { list: ['List', (w, e, x) => {
    const l = S.fleet.length ? S.fleet : x ? [{ name: 'Home', state: { now: { cpu: 12, mem: 41 } } }, { name: 'Backup', state: { now: { cpu: 3, mem: 22 } } }, { name: 'Old laptop', state: { down: true } }] : [];
    return [head(w, 'Servers'), l.length ? list(e, l.map((s) => { const n = s.state?.now; return line(s.state?.down ? 'bad' : n ? 'on' : 'off', s.name, s.state?.down ? 'not answering' : n ? `${pct(n.cpu)} busy, ${pct(n.mem)} memory` : 'checking', () => launch('servers', { id: s.id })); })) : todo('Add other servers to watch them here.', 'Add a server', () => launch('servers'))];
  }] } },
  sites: { name: 'Websites', about: 'Are your sites up, and how fast', thing: 'globe', on: 'sites', sizes: ['m', 's', 'l', 't'], faces: { list: ['List', (w, e) => [head(w, 'Websites'), prefs.links.length ? list(e, prefs.links.map((l) => { const s = S.sites[l.id]; return line(s ? (s.up ? 'on' : 'bad') : 'off', l.name, s ? (s.up ? `${s.ms} ms` : 'down') : 'checking', () => launch(l.id)); })) : wait('Add a website to your home screen and it is watched here.')]] } },
  note: { name: 'Note', about: 'Write something down, on every device', thing: 'note', on: 'note', ink: '#F0C463', sizes: ['s', 'm', 'l', 't', 'xl'], faces: { ruled: ['Ruled', (w) => paper(w, 'ruled')], plain: ['Plain', (w) => paper(w, '')] } },
  todo: { name: 'To do', about: 'A short list to tick off', thing: 'text', on: 'todo', sizes: ['m', 'l', 't'], faces: { list: ['List', (w, e, x) => {
    const redo = () => { store(0); drawWidgets('todo'); }, i = h('input', { type: 'text', placeholder: 'Add something', 'aria-label': 'Add to the list', maxlength: 200 }), l = prefs.todo.length || !x ? prefs.todo : [{ text: 'Renew the domain' }, { text: 'Water the plants', done: true }];
    return [head(w, 'To do'), h('div', { class: 'wls' }, l.slice(0, room(e, 32, 92)).map((t) => h('div', { class: 'wl' }, h('label', { class: `grow todo ${t.done ? 'done' : ''}` }, h('input', { type: 'checkbox', class: 'tick', checked: !!t.done, onchange: (c) => { t.done = c.target.checked; c.target.blur(); redo(); } }), h('span', { class: 'cut' }, t.text)), ib('x', `Remove ${t.text}`, () => { prefs.todo = prefs.todo.filter((y) => y !== t); redo(); })))),
      h('form', { onsubmit: (s) => { s.preventDefault(); const v = i.value.trim(); if (!v || prefs.todo.length > 99) return; prefs.todo.unshift({ text: v }); i.blur(); redo(); e.querySelector('form input')?.focus(); } }, i)];
  }] } },
  sign: { name: 'Sign', about: 'Your own words, on enamel', thing: null, on: '', panel: 'enamel', sizes: ['m', 'strip', 'chip', 's', 'l', 'xl'], faces: { sign: ['Sign', (w) => { const t = (w.text || S.info.hostname || 'My server').split('\n').slice(0, 4); return h('div', { class: 'sign', style: { '--n': t.length, '--c': Math.max(3, ...t.map((x) => [...x].length)) } }, t.map((x) => h('b', {}, x || '\u00a0'))); }] } },
  photo: { name: 'Picture', about: 'One of your own, in a frame', thing: null, on: '', sizes: ['s', 'm', 't', 'l', 'xl'], faces: {
    frame: ['White frame', (w, e, x) => (w.pic ? h('figure', { class: 'photo' }, h('img', { src: link(`pictures/${w.pic}`), alt: w.title || 'Your picture' }), w.title && h('figcaption', { class: 'cut' }, w.title)) : x ? h('div', { class: 'calm' }, thing('photo')) : todo('No picture yet.', 'Choose one', () => configure(w), 'image'))],
    full: ['No frame', (w, e, x) => (w.pic ? h('img', { class: 'cover', src: link(`pictures/${w.pic}`), alt: w.title || 'Your picture' }) : x ? h('div', { class: 'calm' }, thing('image')) : todo('No picture yet.', 'Choose one', () => configure(w), 'image'))],
  } },
  countdown: { name: 'Countdown', about: 'Days until something you look forward to', thing: null, on: 'clock', sizes: ['s', 'm', 'chip', 'l'], faces: { days: ['Days', (w) => { const n = daysTo(w.date || nextYear()), a = Math.abs(n); return h('div', { class: 'left' }, h('b', { class: 'num' }, n ? String(a) : 'Today'), h('span', {}, n ? `${a === 1 ? 'day' : 'days'} ${n > 0 ? 'until' : 'since'} ` : '', h('strong', {}, w.text || 'New Year'))); }] } },
  zones: { name: 'World clock', about: 'The time in other places', thing: 'globe', on: 'clock', sizes: ['m', 's', 'l', 't'], faces: {
    list: ['List', (w, e) => [head(w, 'World clock'), list(e, zones(w).map((z) => line(null, placeOf(z), h('b', {}, bigTime(new Date(), z)))))]],
    dials: ['Dials', (w) => h('div', { class: 'dials' }, zones(w).slice(0, w.size === 's' ? 1 : 3).map((z) => { const p = parts(z); return h('div', { role: 'img', 'aria-label': `${placeOf(z)} ${p.h}:${String(p.m).padStart(2, '0')}` }, clockFace(p, true), h('span', { class: 'cut' }, placeOf(z))); })), ['m', 's']],
  } },
  news: { name: 'News', about: 'Headlines from feeds you choose', thing: 'reader', on: 'clock', sizes: ['l', 'm', 't', 'xl'], faces: { list: ['Headlines', (w, e, x) => {
    const feeds = w.feeds?.length ? w.feeds : prefs.feeds; if (!feeds.length && !x) return [head(w, 'News'), todo('Which site should the headlines come from?', 'Add a feed', () => configure(w))];
    const all = feeds.length ? feeds.map((u) => get(`news?${q({ url: u })}`, 15, 'clock', x && { name: 'News', items: HEADLINES })) : [{ v: { name: 'News', items: HEADLINES } }], items = [], bad = all.find((f) => f.e);
    for (let i = 0; i < 12; i++) for (const f of all) if (f.v?.items[i]) items.push({ ...f.v.items[i], from: f.v.name });
    return [head(w, feeds.length < 2 && all[0].v?.name ? all[0].v.name : 'News'), items.length ? h('div', { class: 'wls news' }, items.slice(0, room(e, 48) * (wide(e) > 500 ? 2 : 1)).map((n) => h('a', { href: n.link, target: '_blank', rel: 'noopener noreferrer' }, n.title))) : wait(bad ? bad.e.message : 'Fetching headlines')];
  }] } },
  backups: { name: 'Backups', about: 'When each thing was last saved', thing: 'backups', on: 'clock', sizes: ['m', 'l', 's', 't'], faces: { list: ['List', (w, e, x) => {
    const b = get('backups', 5, 'clock', x && { places: ['nextcloud', '_settings', 'gitea'].map((place, i) => ({ place, copies: [{ when: Date.now() / 1000 - 3600 * (5 + i) }] })) }).v;
    return [head(w, 'Backups'), !b ? wait('Looking') : b.places.length ? list(e, b.places.map((p) => { const old = Date.now() / 1000 - p.copies[0].when > 8 * 86400; return line(old ? 'warn' : 'on', placeName(p.place), ago(p.copies[0].when), () => launch('backups')); })) : todo('Nothing is backed up yet.', 'Set up backups', () => launch('backups'))];
  }] } },
  tasks: { name: 'Recent work', about: 'Installs, updates and backups', thing: 'activity', on: 'jobs', sizes: ['m', 'l', 't'], faces: { list: ['List', (w, e) => [head(w, 'Recent work'), S.jobs.length ? list(e, S.jobs.map((j) => line({ done: 'on', failed: 'bad', running: 'warn' }[j.status] || 'off', j.title, { done: 'done', failed: 'failed', running: 'at work', cancelled: 'cancelled' }[j.status], () => launch('activity', { job: j.id })))) : wait('Nothing has run yet')]] } },
  commands: { name: 'Commands', about: 'Run your saved commands with one press', thing: 'terminal', on: 'apps', panel: 'slate', sizes: ['m', 's', 'l', 't'], faces: { list: ['Buttons', (w, e, x) => {
    const l = prefs.snippets.length ? prefs.snippets : x ? [{ name: 'Disk space' }, { name: 'Who is signed in' }, { name: 'Restart nginx' }] : [];
    return [head(w, 'Commands'), l.length ? h('div', { class: 'wls' }, l.slice(0, room(e, 36)).map((s) => h('button', { type: 'button', class: 'wl run', onclick: () => launch('terminal', { run: s }) }, icon('play'), h('span', { class: 'grow cut' }, s.name)))) : todo('Save a command in the Terminal and it gets a button here.', 'Open the Terminal', () => launch('terminal'), 'terminal')];
  }] } },
  spend: { name: 'AI spending', about: 'This month, against your limit', thing: null, on: 'clock', sizes: ['s', 'm', 'chip'], faces: { sum: ['Sum', (w, e, x) => { const s = get('spend', 2, 'clock', x && { total: 3.2, budget: 10, models: [] }).v; return s ? h('button', { type: 'button', class: 'left', onclick: () => launch('ai', { tab: 'usage' }) }, h('b', { class: 'num' }, `$${s.total.toFixed(2)}`), h('span', {}, s.budget ? `of $${s.budget.toFixed(0)} for AI this month` : 'spent on AI this month'), s.budget > 0 && h('div', { class: `track ${s.total / s.budget > .9 ? 'hot' : ''}` }, h('i', { style: { '--v': Math.min(1, s.total / s.budget) } }))) : wait('Adding up'); }] } },
  search: { name: 'Search', about: 'Find apps, files and actions', thing: null, on: '', sizes: ['strip', 'chip'], faces: { bar: ['Bar', () => h('button', { type: 'button', class: 'find', onclick: spotlight }, icon('search'), h('span', { class: 'grow cut' }, 'Search everything'), h('kbd', { class: 'hide-p' }, 'Ctrl K'))] } },
};
const zones = (w) => (w.zones?.length ? w.zones : prefs.zones).filter((z) => { try { parts(z); return true; } catch { return false; } });
/** Longer notes are written smaller, so all of a note shows on its paper for as long as that can be read. */
function small(e) {
  for (const [fs, lh] of [[16, 24], [15, 21], [14, 19], [13, 17]]) { e.style.setProperty('--fs', `${fs}px`); e.style.setProperty('--lh', `${lh}px`); if (e.scrollHeight <= e.clientHeight + 1) return; }
}
function paper(w, cls) {
  const seen = new ResizeObserver(([x]) => { if (x.target.isConnected) small(x.target); }), t = h('textarea', { class: `sheet ${cls}`, 'aria-label': w.title || 'Note', placeholder: 'Write here. It saves by itself.', spellcheck: false, value: w.text || '', oninput: (v) => { const own = prefs.widgets.find((x) => x.id === w.id) || w; own.text = w.text = v.target.value.slice(0, 20000); small(t); store(900); } });
  seen.observe(t);
  return [w.title && h('h3', { class: 'wt' }, h('span', { class: 'cut' }, w.title)), t];
}

/** The questions a widget has of its own, for its settings dialog. `v` is changed in place. */
export function options(v, show) {
  const text = (label, key, o = {}, help) => field(label, h('input', { value: v[key] || '', ...o, oninput: (e) => { v[key] = e.target.value; show(); } }), help);
  const okZone = (z) => { try { parts(z); return true; } catch { return false; } };
  const lines = (label, key, now, o, help) => field(label, h('textarea', { rows: 4, class: 'mono', spellcheck: false, value: (now || []).join('\n'), ...o, onchange: (e) => {
    v[key] = [...new Set(e.target.value.split('\n').map((x) => x.trim()).filter(Boolean))].slice(0, 8);
    if (key === 'zones') { v[key] = v[key].map((x) => x.replace(/ /g, '_')); const bad = v[key].find((z) => !okZone(z)); if (bad) toast(`${bad} is not a known place`, { bad: true }); }
    show();
  } }), help);
  switch (v.kind) {
    case 'health': return [h('label', { class: 'field' }, h('span', {}, 'Show'), h('select', { onchange: (e) => { v.show = e.target.value; show(); } }, SHOW.map(([k, n]) => h('option', { value: k, selected: (v.show || '') === k }, n))))];
    case 'clock': return [field('Place', h('input', { value: v.zone || '', placeholder: 'This device', autocomplete: 'off', onchange: (e) => { const z = e.target.value.trim().replace(/ /g, '_'); if (z && !okZone(z)) return toast(`${z} is not a known place`, { bad: true }); v.zone = z; show(); } }), 'Leave it empty for your own time, or write a place such as Europe/London')];
    case 'zones': return [lines('One place on each line', 'zones', v.zones || prefs.zones, {}, 'For example Asia/Kolkata, Asia/Dubai or America/New_York')];
    case 'news': return [lines('One feed address on each line', 'feeds', v.feeds || prefs.feeds, { placeholder: 'https://hnrss.org/frontpage' }, 'Your server fetches them, so the sites do not see your device.')];
    case 'sign': return [field('Words', h('textarea', { rows: 2, maxlength: 120, value: v.text || '', placeholder: S.info.hostname || 'My server', oninput: (e) => { v.text = e.target.value; show(); } }))];
    case 'countdown': return [h('div', { class: 'pair' }, field('Date', h('input', { type: 'date', value: v.date || nextYear(), onchange: (e) => { v.date = e.target.value; show(); } })), text('What for', 'text', { placeholder: 'New Year', maxlength: 40 }))];
    case 'photo': return [btn(v.pic ? 'Choose another picture' : 'Choose a picture', () => pickPicture(([f]) => sendPicture(f, 1400).then((id) => { v.pic = id; show(); }, oops)), { icon: 'upload' })];
    case 'weather': {
      const box = h('div', { class: 'stack', style: { gap: '6px' } }), look = () => findTown(v, show, box, i.value.trim()).catch(oops);
      const i = h('input', { type: 'text', placeholder: 'Town or city', 'aria-label': 'Town or city', value: v.city?.name || prefs.city?.name || '', onkeydown: (e) => { if (e.key === 'Enter') { e.preventDefault(); look(); } } });
      return [field('Town', h('div', { style: { display: 'flex', gap: '8px' } }, i, btn('Find', look, { icon: 'search' })), 'Your server asks open-meteo.com about the rounded position of the town. Nothing about you is sent. The service is free as long as you earn no money with it.'), box, h('label', { class: 'line' }, h('span', { class: 'grow' }, 'Use Fahrenheit'), h('input', { type: 'checkbox', checked: prefs.fahrenheit, onchange: (e) => { prefs.fahrenheit = e.target.checked; show(); } }))];
    }
    case 'launcher': {
      const on = new Set(v.apps?.length ? v.apps : FAVOURITES);
      return [h('div', { class: 'field' }, h('span', {}, 'Which ones'), h('div', { class: 'choose' }, catalogue().map((a) => h('button', { type: 'button', 'aria-pressed': String(on.has(a.id)), title: a.name, 'aria-label': a.name, onclick: (e) => { const b = e.currentTarget; if (on.has(a.id)) on.delete(a.id); else on.add(a.id); b.setAttribute('aria-pressed', String(on.has(a.id))); v.apps = [...on]; show(); } }, tile(a))))),
        h('label', { class: 'line' }, h('span', { class: 'grow' }, 'Write the names below'), h('input', { type: 'checkbox', checked: !!v.names, onchange: (e) => { v.names = e.target.checked; show(); } }))];
    }
    default: return [];
  }
}
