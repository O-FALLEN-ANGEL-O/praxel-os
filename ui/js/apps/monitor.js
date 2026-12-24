import { h, fill, api, btn, ib, bytes, dur, seg, confirm, toast } from '../core.js';
import { register, launch } from '../shell.js';
import { gauge, meter, diskName } from '../faces.js';

const rate = (v) => `${bytes(v)}/s`;
const pc = (v) => `${(v || 0).toFixed(v < 10 ? 1 : 0)}%`;
const twelve = () => document.documentElement.dataset.clock !== '24';
/** A line with its area, one axis and a readout that follows the pointer. series: [{ key, name, color }], at most two. */
export function chart(series, fmt, max) {
  const W = 600, H = 120, NS = 'http://www.w3.org/2000/svg';
  const el = (t, a) => { const e = document.createElementNS(NS, t); for (const [k, v] of Object.entries(a)) e.setAttribute(k, v); return e; };
  const svg = el('svg', { viewBox: `0 0 ${W} ${H}`, preserveAspectRatio: 'none', role: 'img', tabindex: 0 });
  const hair = el('line', { class: 'hair', y1: 0, y2: H, visibility: 'hidden' });
  const tip = h('div', { class: 'tip', hidden: true }), from = h('span', { class: 'num' }), top = h('span', { class: 'num' });
  let data = [], at = -1;
  const box = h('div', { class: 'chart' }, svg, tip, h('div', { class: 'axis' }, from, top, h('span', {}, 'now')));
  const show = (i) => {
    at = Math.max(0, Math.min(data.length - 1, i));
    const d = data[at]; if (!d) return;
    const x = at / Math.max(1, data.length - 1);
    hair.setAttribute('x1', x * W); hair.setAttribute('x2', x * W); hair.setAttribute('visibility', 'visible');
    fill(tip, h('div', { class: 'muted' }, new Date(d.t * 1000).toLocaleTimeString([], { hour12: twelve() })), series.map((s) => h('div', {}, series.length > 1 && [h('span', { class: 'key', style: { '--c': s.color } }), ' '], h('b', { class: 'num' }, fmt(d[s.key])), ' ', h('span', { class: 'muted' }, s.name))));
    tip.hidden = false;
    tip.style.left = `${x * 100}%`; tip.style.translate = x > .5 ? 'calc(-100% - 10px)' : '10px';
  };
  const hide = () => { at = -1; tip.hidden = true; hair.setAttribute('visibility', 'hidden'); };
  svg.addEventListener('pointermove', (e) => { const r = svg.getBoundingClientRect(); show(Math.round((e.clientX - r.left) / r.width * (data.length - 1))); });
  svg.addEventListener('pointerleave', hide); svg.addEventListener('blur', hide);
  svg.addEventListener('focus', () => { if (at < 0) show(data.length - 1); });
  svg.addEventListener('keydown', (e) => { const d = { ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (d) { e.preventDefault(); show(at + d); } });
  box.set = (d) => {
    data = d;
    const peak = max || Math.max(1024, ...d.flatMap((p) => series.map((s) => p[s.key]))) * 1.15;
    const pt = (p, i, k) => `${(i / Math.max(1, d.length - 1) * W).toFixed(1)},${(H - Math.min(1, p[k] / peak) * (H - 3)).toFixed(1)}`;
    svg.replaceChildren(...[0, .5, 1].map((y) => el('line', { class: 'grid', x1: 0, x2: W, y1: y * H, y2: y * H })));
    if (d.length > 1) for (const s of series) {
      const line = d.map((p, i) => pt(p, i, s.key)).join(' ');
      const a = el('polygon', { class: 'area', points: `0,${H} ${line} ${W},${H}` }), l = el('polyline', { class: 'ln', points: line });
      for (const e of [a, l]) e.style.setProperty('--c', s.color);
      svg.append(a, l);
    }
    svg.append(hair);
    const l = d.at(-1);
    svg.setAttribute('aria-label', l ? series.map((s) => `${s.name}: now ${fmt(l[s.key])}`).join(', ') : 'Collecting data');
    from.textContent = d.length ? new Date(d[0].t * 1000).toLocaleTimeString([], { hour: 'numeric', minute: '2-digit', hour12: twelve() }) : '';
    top.textContent = `top line ${fmt(peak)}`;
    if (at >= 0) show(at);
  };
  return box;
}
const A = 'var(--series-1)', B = 'var(--series-2)';

/** The needles on the panel, from the newest reading. */
function needles(m) {
  return [{ name: 'Processor', v: m.now?.cpu, sub: `load ${m.load.map((v) => v.toFixed(1)).join(', ')}` },
    { name: 'Memory', v: m.mem.used * 100 / (m.mem.total || 1), sub: `${bytes(m.mem.used)} of ${bytes(m.mem.total)}` },
    ...m.disks.slice(0, 2).map((d) => ({ name: diskName(d), v: d.pct, sub: `${bytes(d.free)} free` })),
    m.temp && { name: 'Heat', v: m.temp, text: `${Math.round(m.temp)}°`, sub: 'degrees Celsius' }].filter(Boolean);
}
function overview(box) {
  let span = 'recent', dials = [];
  const mk = (title, series, fmt, max) => { const c = chart(series, fmt, max), now = h('span', { class: 'num' }); return { c, now, series, fmt, el: h('div', { class: 'card' }, h('div', { class: 'chead' }, h('h3', {}, title), now), c) }; };
  const charts = [mk('Processor', [{ key: 'cpu', name: 'Processor', color: A }], pc, 100), mk('Memory', [{ key: 'mem', name: 'Memory', color: A }], pc, 100),
    mk('Network', [{ key: 'rx', name: 'In', color: A }, { key: 'tx', name: 'Out', color: B }], rate), mk('Disk activity', [{ key: 'read', name: 'Read', color: A }, { key: 'write', name: 'Written', color: B }], rate)];
  const panel = h('div', { class: 'instruments', 'data-whole': '' }), facts = h('div', { class: 'facts' }), cores = h('div', { class: 'cores' }), disks = h('div', { class: 'cards wide' }), wait = h('p', { hidden: true }, 'The 24-hour view fills in as the server runs. It starts again with PraxelOS.');
  fill(box, h('div', { class: 'pad stack' }, panel, facts,
    h('div', { class: 'lead1' }, h('div', {}, h('h2', {}, 'Over time'), wait), seg([['recent', '5 minutes'], ['day', '24 hours']], span, (v) => { span = v; tick(); }, 'Time range')),
    h('div', { class: 'cards wide' }, charts.map((c) => c.el)),
    h('section', { class: 'card' }, h('h2', {}, 'Processor cores'), cores), h('section', { class: 'card' }, h('h2', {}, 'Storage'), disks)));
  const tick = async () => {
    try {
      const [m, d] = await Promise.all([api('metrics'), api(`metrics/${span}`)]);
      if (!box.isConnected) return;
      const l = needles(m), n = m.now;
      if (dials.length === l.length) dials.forEach((g, i) => g.set(l[i])); else fill(panel, dials = l.map(gauge));
      wait.hidden = span !== 'day' || d.length > 2;
      for (const c of charts) { c.c.set(d); fill(c.now, n && (c.series.length > 1 ? c.series.map((s) => h('span', { class: 'key', style: { '--c': s.color, 'margin-right': '12px' } }, `${s.name} ${c.fmt(n[s.key])}`)) : h('b', {}, c.fmt(n[c.series[0].key])))); }
      const f = (k, v) => v && h('div', {}, h('span', { class: 'muted' }, k), h('b', { class: 'num' }, v));
      fill(facts, f('Running for', dur(m.uptime)), f('Disk cache', bytes(m.mem.cached)), m.mem.swap_total > 0 && f('Swap', `${bytes(m.mem.swap_used)} of ${bytes(m.mem.swap_total)}`), n && f('Network', `${rate(n.rx)} in, ${rate(n.tx)} out`));
      fill(cores, m.cores.map((v, i) => meter(`Core ${i + 1}`, v, pc(v))));
      fill(disks, m.disks.map((x) => meter(x.mount === '/' ? 'Main disk' : x.mount, x.pct, `${bytes(x.used)} of ${bytes(x.total)}`)));
    } catch { /* keep the last picture */ }
  };
  return tick;
}
function processes(box) {
  let sort = 'cpu', text = '', list = [];
  const body = h('tbody'), heads = {};
  const search = h('input', { type: 'search', placeholder: 'Find a process', 'aria-label': 'Find a process', oninput: (e) => { text = e.target.value.toLowerCase(); draw(); } });
  const th = (k, l, c = '') => heads[k] = h('th', { class: c }, h('button', { type: 'button', onclick: () => { sort = k; draw(); } }, l));
  fill(box, h('div', { class: 'bar' }, search), h('div', { class: 'scroll' }, h('table', {}, h('thead', {}, h('tr', {}, th('name', 'Name'), th('cpu', 'Processor', 'r'), th('mem', 'Memory', 'r'), th('user', 'User', 'hide-s'), th('pid', 'Number', 'r hide-s'), h('th', {}, h('span', { class: 'sr' }, 'Actions')))), body)));
  const end = (p, force) => confirm(force ? `Force ${p.name} to stop?` : `Stop ${p.name}?`, force ? 'It stops at once and may lose unsaved work.' : 'It is asked to close cleanly.', force ? 'Force stop' : 'Stop', async () => { await api('processes', { body: { pid: p.pid, force } }); toast(`${p.name}: stop requested`, force ? {} : { action: 'Force stop', run: () => end(p, true) }); });
  const draw = () => {
    for (const [k, e] of Object.entries(heads)) e.firstChild.setAttribute('aria-pressed', String(k === sort));
    const v = list.filter((p) => `${p.name} ${p.cmd} ${p.user} ${p.pid}`.toLowerCase().includes(text)).sort((a, b) => (typeof a[sort] === 'string' ? a[sort].localeCompare(b[sort]) : sort === 'pid' ? a.pid - b.pid : b[sort] - a[sort])).slice(0, 150);
    fill(body, v.map((p) => h('tr', {}, h('td', { title: p.cmd || p.name }, p.name), h('td', { class: 'r' }, pc(p.cpu)), h('td', { class: 'r' }, bytes(p.mem)), h('td', { class: 'hide-s' }, p.user), h('td', { class: 'r hide-s' }, p.pid), h('td', { class: 'r' }, ib('x', `Stop ${p.name}`, () => end(p))))));
    if (!v.length) fill(body, h('tr', {}, h('td', { colspan: 6, class: 'muted' }, text ? 'No process matches' : 'Loading')));
  };
  return async () => { try { list = await api('processes'); if (!body.contains(document.activeElement)) draw(); } catch { /* next round */ } };
}
register({ id: 'monitor', name: 'Monitor', icon: 'activity', w: 900, h: 640, words: 'cpu memory disk network processes performance', render(ctx) {
  let tick, tab = 'overview';
  const box = h('div', { class: 'scroll col', style: { overflow: 'hidden' } });
  const show = (t) => { tab = t; tick = (t === 'overview' ? overview : processes)(box); tick(); };
  ctx.body.append(h('div', { class: 'bar' }, seg([['overview', 'Overview'], ['processes', 'Processes']], tab, show, 'View'), h('span', { class: 'grow' }), btn('All servers', () => launch('servers'), { icon: 'server' })), box);
  show(tab);
  ctx.every(2500, () => tick());
} });
