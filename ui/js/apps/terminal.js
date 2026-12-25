import { h, fill, icon, api, btn, ib, oops, empty, ago, loading, menu, dialog, field, isPhone, toast, copyText, link as address } from '../core.js';
import { prefs, save } from '../prefs.js';
import { zoom } from '../zoom.js';
import { register } from '../shell.js';
import { locked } from '../door.js';

const css = (v) => getComputedStyle(document.documentElement).getPropertyValue(v).trim();
/** A dark screen in every theme, in the same inks as the drawings. */
const theme = () => { const black = document.documentElement.dataset.theme === 'amoled' || document.documentElement.dataset.theme === 'contrast', bg = black ? '#000000' : '#12181B';
  return { background: bg, foreground: '#EFE8DA', cursor: '#E9B154', cursorAccent: bg, selectionBackground: '#E9B15455', black: '#36444B', red: '#F0957B', green: '#9CC383', yellow: '#E9B154', blue: '#7FB9D6', magenta: '#D9A3B8', cyan: '#94D0C6', white: '#EFE8DA', brightBlack: '#8C9A98', brightRed: '#F7B39F', brightGreen: '#B7D8A2', brightYellow: '#F3CB85', brightBlue: '#A9D2E6', brightMagenta: '#E8C2D0', brightCyan: '#B8E3DC', brightWhite: '#FFFDF7' }; };
/** The screen itself is a library. It loads with the first terminal, not with the page. */
let coming;
const lib = (n) => new URL(`../../vendor/${n}`, import.meta.url).href;
const file = (tag, o) => new Promise((ok, no) => { const e = Object.assign(document.createElement(tag), o); e.onload = ok; e.onerror = () => no(new Error('The terminal did not load. Check your connection')); document.head.append(e); });
const screen = () => coming ||= Promise.all([file('link', { rel: 'stylesheet', href: lib('xterm.css') }), file('script', { src: lib('xterm.js') }), file('script', { src: lib('addon-fit.js') }), document.fonts.load('14px "JetBrains Mono"').catch(() => {})]).catch((e) => { coming = null; throw e; });

register({ id: 'terminal', name: 'Terminal', icon: 'terminal', w: 820, h: 500, words: 'shell ssh console command', render(ctx) {
  const tabs = new Map(); let on = null, ctrl = false, panes = 1, seen = [];
  const strip = h('div', { class: 'tabs', role: 'group', 'aria-label': 'Open terminals' }), box = h('div', { class: 'term' });
  const split = ib('columns-2', 'Show two terminals side by side', () => { panes = panes === 1 ? 2 : 1; split.classList.toggle('on', panes === 2); if (panes === 2 && tabs.size < 2) return fresh({}); if (on) show(on); }, { class: 'hide-s' });
  const snips = ib('zap', 'Saved commands', (e) => snippets(e.currentTarget));
  const plus = ib('plus', 'New terminal', (e) => pick(e.currentTarget));
  const keyRow = h('div', { class: 'keys' });
  const to = (t, s) => { if (t?.ws?.readyState === 1) t.ws.send(new TextEncoder().encode(s)); }, send = (s) => to(tabs.get(on), s);
  const CTRL = h('button', { type: 'button', 'aria-pressed': 'false', onclick: () => setCtrl(!ctrl) }, 'Ctrl');
  const setCtrl = (v) => { ctrl = v; CTRL.classList.toggle('on', v); CTRL.setAttribute('aria-pressed', String(v)); };
  fill(keyRow, CTRL, [['Esc', '\x1b'], ['Tab', '\t'], ['↑', '\x1b[A'], ['↓', '\x1b[B'], ['←', '\x1b[D'], ['→', '\x1b[C'], ['^C', '\x03'], ['|', '|'], ['/', '/'], ['~', '~'], ['-', '-']].map(([l, s]) => h('button', { type: 'button', 'aria-label': { '↑': 'Up', '↓': 'Down', '←': 'Left', '→': 'Right', '^C': 'Stop, Control C' }[l] || l, onclick: () => send(s) }, l)));
  // Tapping a key must not close the phone's keyboard.
  keyRow.addEventListener('pointerdown', (e) => e.preventDefault());
  const drawTabs = () => { fill(strip, [...tabs.values()].map((t) => h('div', { class: 'tab', 'data-on': String(t.id === on) }, h('button', { type: 'button', class: 'cut', 'aria-pressed': String(t.id === on), onclick: () => show(t.id) }, t.title), ib('x', `End ${t.title}`, () => { api(`terminals/${t.id}`, { method: 'DELETE' }).catch(() => {}); drop(t.id); })))); strip.querySelector('[data-on=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }); };
  function drop(id) { const t = tabs.get(id); if (!t) return; t.gone = true; t.ws?.close(); t.x.dispose(); t.el.remove(); tabs.delete(id); if (on === id) { on = null; const n = [...tabs.keys()].at(-1); if (n) show(n); else none(); } drawTabs(); }
  const none = () => fill(box, empty('terminal', 'No terminal is open', 'Terminals keep running on your server, even when you close this window.', btn('New terminal', () => fresh({}), { kind: 'primary' })));
  function show(id) {
    on = id; if (box.firstChild && !tabs.size) fill(box); box.querySelector('.empty,.sk')?.remove();
    // The last used terminals stay visible, oldest on the left.
    seen = [id, ...seen.filter((x) => x !== id && tabs.has(x))];
    const vis = panes === 2 ? [...tabs.keys()].filter((x) => seen.slice(0, 2).includes(x)) : [id];
    box.classList.toggle('two', vis.length === 2);
    for (const t of tabs.values()) { t.el.hidden = !vis.includes(t.id); t.el.classList.toggle('on', t.id === id); }
    drawTabs(); requestAnimationFrame(() => { vis.forEach((x) => size(tabs.get(x))); tabs.get(id)?.x.focus(); });
  }
  function snippets(at) {
    const l = prefs.snippets;
    menu([...l.map((s, i) => ({ label: s.name, icon: 'zap', run: () => { send(s.text.replace(/\n/g, '\r') + (s.enter ? '\r' : '')); tabs.get(on)?.x.focus(); } })), l.length ? null : false,
      { label: 'Save a command', icon: 'plus', run: () => edit() }, l.length > 0 && { label: 'Change saved commands', icon: 'pencil', run: () => dialog({ title: 'Saved commands', body: h('div', {}, l.map((s) => h('div', { class: 'line' }, h('div', { class: 'grow' }, h('div', {}, s.name), h('p', { class: 'mono cut' }, s.text)), h('button', { type: 'button', class: 'btn', onclick: (e) => { e.target.closest('dialog').close(); edit(s); } }, 'Edit')))) }) }], at);
  }
  function edit(s) {
    const name = h('input', { value: s?.name || '', required: true, maxlength: 40 }), text = h('textarea', { class: 'mono', rows: 3, required: true, spellcheck: false, value: s?.text || '' }), enter = h('input', { type: 'checkbox', class: 'tick', checked: s ? s.enter : true });
    dialog({ title: s ? 'Change command' : 'Save a command', body: [field('Name', name), field('Command', text), h('label', { class: 'check1' }, enter, 'Press Enter after it')], actions: [s && { label: 'Delete', kind: 'danger', run: (d) => { prefs.snippets = prefs.snippets.filter((x) => x !== s); save(); d.close(); } }, { label: 'Save', main: true, run: () => { const n = { name: name.value.trim(), text: text.value, enter: enter.checked }; prefs.snippets = s ? prefs.snippets.map((x) => (x === s ? n : x)) : [...prefs.snippets, n]; save(); toast('Saved'); } }].filter(Boolean) });
  }
  // The terminal finds the letter under the pointer in pixels of the screen, so it is not enlarged itself: its letters are.
  const letters = () => (matchMedia('(max-width:819px)').matches ? 13 : 14) * zoom();
  function size(t) { if (!t || t.el.hidden || !t.el.clientWidth) return; if (t.x.options.fontSize !== letters()) t.x.options.fontSize = letters(); t.fit.fit(); if (t.ws?.readyState === 1) t.ws.send(JSON.stringify({ rows: Math.max(2, t.x.rows), cols: Math.max(2, t.x.cols) })); }
  function attach(id, title, keep) {
    if (tabs.has(id)) return show(id);
    const el = h('div', { class: 'tty' });
    const x = new window.Terminal({ fontFamily: css('--mono'), fontSize: letters(), lineHeight: 1.15, theme: theme(), cursorBlink: document.documentElement.dataset.motion !== 'off', scrollback: 5000 });
    const fit = new window.FitAddon.FitAddon(), t = { id, title, keep, el, x, fit, tries: 0 };
    x.loadAddon(fit); tabs.set(id, t); box.append(el); el.addEventListener('pointerdown', () => { if (on !== id) show(id); }); x.open(el);
    // Not only what you type: programs ask the terminal things, and its answer belongs to the one that was asked.
    x.onData((d) => { if (t.deaf) return; if (ctrl && d.length === 1) { const c = d.toUpperCase().charCodeAt(0); setCtrl(false); if (c >= 64 && c < 96) return to(t, String.fromCharCode(c - 64)); } to(t, d); });
    x.attachCustomKeyEventHandler((e) => {
      if (e.type !== 'keydown' || !e.ctrlKey || !e.shiftKey) return true;
      if (e.code === 'KeyC') { copyText(x.getSelection(), ''); e.preventDefault(); return false; }
      return e.code !== 'KeyV'; // the browser pastes
    });
    const link = () => {
      const ws = t.ws = new WebSocket(`${location.protocol === 'https:' ? 'wss' : 'ws'}://${location.host}${address(`terminals/${id}/ws`)}`);
      ws.binaryType = 'arraybuffer';
      ws.onopen = () => { if (t.tries) x.reset(); t.tries = 0; size(t); };
      let old = false; // What comes next was on a screen before, so its questions are answered already.
      ws.onmessage = (e) => {
        if (typeof e.data === 'string') { const m = JSON.parse(e.data); old = !!m.old; if (m.ended) drop(id); return; }
        if (old) { old = false; t.deaf = true; x.write(new Uint8Array(e.data), () => { t.deaf = false; }); } else x.write(new Uint8Array(e.data));
      };
      ws.onclose = async () => {
        if (t.gone) return;
        if (locked()) { document.addEventListener('signed-in', () => { if (!t.gone) { t.tries = 1; link(); } }, { once: true }); return; } // the door is closed: it goes on afterwards
        const live = await api('terminals').catch(() => null);
        if (live && !live.some((v) => v.id === id)) return keep ? again(t) : drop(id);
        if (t.tries++ === 0) x.write('\r\n\x1b[33mConnection lost. Trying again...\x1b[0m\r\n');
        setTimeout(() => { if (!t.gone) link(); }, Math.min(8000, 700 * t.tries));
      };
    };
    link(); show(id);
  }
  const held = (o) => o.keep && { keep: o.keep, host: o.host || '' };
  /** PraxelOS started again, perhaps as a newer version. A kept terminal went on meanwhile, so it comes back into its place. */
  async function again(t) {
    const l = await api(`terminals/saved${t.keep.host ? `?host=${t.keep.host}` : ''}`).catch(() => []);
    if (!t.gone && l.some((k) => k.name === t.keep.keep)) await fresh(t.keep, t.title);
    drop(t.id);
  }
  async function fresh(o, title) { try { await screen(); const r = await api('terminals', { body: o }); attach(r.id, title || o.container || `Terminal ${tabs.size + 1}`, held(o)); } catch (e) { oops(e); if (!tabs.size) none(); } }
  const keepName = () => `t${Date.now().toString(36)}`;
  /** Kept terminals run in tmux on that server, so they go on through lost connections and restarts of PraxelOS. */
  async function pick(at) {
    const { hosts } = await api('hosts').catch(() => ({ hosts: [] })), kept = await api('terminals/saved').catch(() => []);
    menu([{ label: 'This server', icon: 'terminal', run: () => fresh({}) }, { label: 'This server, always kept', icon: 'archive', run: () => fresh({ keep: keepName() }, 'Kept') },
      ...kept.map((k) => ({ label: `Return to ${k.name} (${ago(k.created)})`, icon: 'undo-2', run: () => fresh({ keep: k.name }, k.name) })), hosts.length ? null : false,
      ...hosts.map((s) => ({ label: s.name, icon: 'server', run: () => host(s, at) }))], at);
  }
  async function host(s, at) {
    const kept = await api(`terminals/saved?host=${s.id}`).catch(() => []);
    if (!kept.length) return fresh({ host: s.id, keep: keepName() }, s.name);
    menu([{ label: `New terminal on ${s.name}`, icon: 'plus', run: () => fresh({ host: s.id, keep: keepName() }, s.name) }, null, ...kept.map((k) => ({ label: `Return to the one from ${ago(k.created)}`, icon: 'undo-2', run: () => fresh({ host: s.id, keep: k.name }, s.name) }))], at);
  }
  ctx.body.style.overflow = 'hidden';
  ctx.body.append(h('div', { class: 'bar', style: { 'flex-wrap': 'nowrap' } }, strip, snips, split, plus), box, keyRow);
  fill(box, loading());
  const see = new ResizeObserver(() => tabs.forEach(size)); see.observe(box);
  const re = () => tabs.forEach((t) => { t.x.options.theme = theme(); }); document.addEventListener('prefs', re);
  ctx.onClose(() => { see.disconnect(); document.removeEventListener('prefs', re); tabs.forEach((t) => { t.gone = true; t.ws?.close(); t.x.dispose(); }); });
  ctx.onfocus = () => tabs.get(on)?.x.focus();
  /** A saved command from the home screen opens its own terminal and runs there. */
  const play = async (s) => { await fresh(s.keep ? { keep: `${s.keep}-${Date.now().toString(36).slice(-5)}` } : {}, s.name); const id = on, t = tabs.get(id); if (!t) return; for (let i = 0; i < 40 && t.ws?.readyState !== 1; i++) await new Promise((r) => { setTimeout(r, 100); }); setTimeout(() => { if (on === id) send(s.text.replace(/\n/g, '\r') + (s.enter ? '\r' : '')); }, 350); };
  const use = (p) => (p?.run ? play(p.run) : p?.host ? host({ id: p.host, name: p.title }, plus) : fresh({ cwd: p?.cwd || '', container: p?.container || '' }, p?.cwd && p.cwd.split('/').pop()));
  ctx.onpayload = use;
  screen().then(() => api('terminals')).then((l) => { l.forEach((t, i) => attach(t.id, t.title === 'This server' ? `Terminal ${i + 1}` : t.title, held(t))); if (!l.length || (ctx.payload && Object.keys(ctx.payload).length)) use(ctx.payload); }).catch((e) => { oops(e); none(); });
} });
