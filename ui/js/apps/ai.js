// Chat with any OpenAI-compatible service or your own Ollama, with a token and cost counter.
import { h, fill, icon, api, btn, ib, ago, seg, load, confirm, toast, oops, empty, dialog, field, note, menu, isPhone, mine, copyText } from '../core.js';
import { register, launch } from '../shell.js';
import { say } from './system.js';

const KNOWN = [['Ollama on this server', 'http://localhost:11434/v1'], ['OpenAI', 'https://api.openai.com/v1'], ['Anthropic', 'https://api.anthropic.com/v1'], ['OpenRouter', 'https://openrouter.ai/api/v1'], ['Groq', 'https://api.groq.com/openai/v1'], ['Another service', 'https://']];
/** First questions that suit the owner of a server. A click puts one in the box, nothing is sent. */
const TRY = ['Write a cron line for every Sunday at 4 in the morning', 'What does "connection refused" usually mean?', 'Explain this log line to me: '];
const money = (v) => (v === 0 ? '$0' : v < .01 ? `$${v.toFixed(4)}` : `$${v.toFixed(2)}`);
const count = (n) => (n > 9999 ? `${(n / 1000).toFixed(n > 99999 ? 0 : 1)}k` : String(n));
/** Enough Markdown for answers: paragraphs, lists, code. Everything goes in as text, never as HTML. */
function rich(t) {
  const inline = (s) => s.split(/(`[^`]+`|\*\*[^*]+\*\*)/).map((x) => (/^`.+`$/.test(x) ? h('code', {}, x.slice(1, -1)) : /^\*\*.+\*\*$/.test(x) ? h('b', {}, x.slice(2, -2)) : x));
  return t.split(/(```[\s\S]*?(?:```|$))/).flatMap((part) => {
    if (part.startsWith('```')) { const code = part.replace(/^```[^\n]*\n?/, '').replace(/```$/, ''); return h('div', { class: 'code1' }, h('pre', { tabindex: 0 }, h('code', {}, code)), h('div', { class: 'copy1' }, ib('copy', 'Copy code', () => copyText(code)))); }
    return part.split(/\n{2,}/).filter((x) => x.trim()).map((p) => {
      const l = p.trim().split('\n');
      if (l.every((x) => /^\s*[-*] /.test(x))) return h('ul', {}, l.map((x) => h('li', {}, inline(x.replace(/^\s*[-*] /, '')))));
      if (l.every((x) => /^\s*\d+[.)] /.test(x))) return h('ol', {}, l.map((x) => h('li', {}, inline(x.replace(/^\s*\d+[.)] /, '')))));
      if (/^#{1,6} /.test(l[0])) return [h('h3', {}, inline(l[0].replace(/^#+ /, ''))), l.length > 1 && h('p', {}, inline(l.slice(1).join('\n')))];
      return h('p', { class: 'lines1' }, inline(p.trim()));
    });
  });
}
register({ id: 'ai', name: 'AI', icon: 'sparkles', w: 900, h: 660, words: 'chat gpt claude ollama llm tokens cost', render(ctx) {
  let tab = ctx.payload?.tab || 'chat', info = { providers: [], chats: [] }, chat = null, stop = null, use = JSON.parse(localStorage.getItem('praxel-ai') || '{}');
  const top = h('div', { class: 'bar' }), box = h('div', { class: 'scroll col', style: { overflow: 'hidden' } });
  const bar = () => fill(top, seg([['chat', 'Chat'], ['usage', isPhone() ? 'Usage' : 'Usage and services']], tab, (t) => { tab = t; show(); }, 'View'), h('span', { class: 'grow' }), tab === 'chat' && [info.chats.length > 0 && ib('history', 'Earlier chats', (e) => menu(info.chats.slice(0, 40).map((c) => ({ label: `${c.title} (${ago(c.t)})`, icon: 'message-circle', run: () => openChat(c.id) })), e.currentTarget)), chat && ib('trash-2', 'Delete this chat', () => confirm('Delete this chat?', 'This cannot be undone.', 'Delete', async () => { await api(`ai/chats/${chat.id}`, { method: 'DELETE' }); chat = null; show(); })), ib('plus', 'New chat', () => { chat = null; show(); })]);
  async function show() {
    try { info = await api('ai'); } catch (e) { return oops(e); }
    bar(); if (tab === 'usage') return usage();
    if (!info.providers.length) return fill(box, empty('ai', 'Nobody is home yet', 'Connect an AI service with your own key, or run a model on this server with Ollama from the App Store.', btn('Add a service', () => edit(), { kind: 'primary' }), btn('Open the App Store', () => launch('store'))));
    talk();
  }
  async function openChat(id) { try { chat = await api(`ai/chats/${id}`); if (info.providers.some((p) => p.id === chat.provider)) use = { provider: chat.provider, model: chat.model }; show(); } catch (e) { oops(e); } }
  function talk() {
    if (!info.providers.some((p) => p.id === use.provider)) use = { provider: info.providers[0].id, model: info.providers[0].model };
    const list = h('div', { class: 'chat' }), say = h('p', { class: 'sr', role: 'status' }), meta = h('span', { class: 'muted small num' }, chat?.cost ? `This chat: ${money(chat.cost)}` : '');
    const add = (role, text) => { const e = h('div', { class: `msg ${role === 'user' ? 'me' : ''}` }, role === 'user' ? text : rich(text)); list.append(e); return e; };
    if (chat) chat.messages.forEach((m) => add(m.role, m.content)); else list.append(empty('ai', 'Ask about anything', 'It knows a lot, and nothing about this server until you tell it.', h('div', { class: 'tries' }, TRY.map((t) => h('button', { type: 'button', onclick: () => { text.value = t; text.focus(); } }, t)))));
    const text = h('textarea', { rows: 1, placeholder: 'Write a message', 'aria-label': 'Message', onkeydown: (e) => { if (e.key === 'Enter' && !e.shiftKey && !isPhone() && !e.isComposing) { e.preventDefault(); go(); } } });
    const named = () => fill(pickM, h('span', { class: 'cut' }, use.model || 'Choose a model'), icon('chevron-down')), pickM = h('button', { type: 'button', class: 'btn plain model1', title: 'Change the model', onclick: () => choose(pickM, named) }), send = ib('send', 'Send', () => (stop ? stop.abort() : go()), { class: 'on' }); named();
    async function go() {
      const t = text.value.trim(); if (!t || stop) return; if (!use.model) return choose(pickM, named);
      list.querySelector('.empty')?.remove(); add('user', t); text.value = ''; const out = add('assistant', ''); fill(out, h('span', { class: 'ring', style: { display: 'block' } }));
      list.scrollTop = 1e9; stop = new AbortController(); fill(send, icon('square')); send.title = 'Stop'; send.setAttribute('aria-label', 'Stop'); say.textContent = 'Answering';
      let got = '', due = false;
      const paint = () => { due = false; const end = list.scrollHeight - list.scrollTop - list.clientHeight < 80; fill(out, rich(got)); if (end) list.scrollTop = 1e9; };
      try {
        const r = await fetch('/api/ai/ask', { method: 'POST', signal: stop.signal, headers: { ...mine(), 'content-type': 'application/json' }, body: JSON.stringify({ chat: chat?.id || '', provider: use.provider, model: use.model, text: t }) });
        if (!r.ok) throw new Error((await r.json().catch(() => ({}))).error || 'The server refused');
        const rd = r.body.pipeThrough(new TextDecoderStream()).getReader(); let buf = '';
        for (;;) {
          const { value, done } = await rd.read(); if (done) break;
          buf += value; const l = buf.split('\n'); buf = l.pop();
          for (const x of l.filter(Boolean).map((y) => JSON.parse(y))) {
            if (x.error) throw new Error(x.error);
            if (x.chat) chat = { ...chat, id: x.chat };
            if (x.t) { got += x.t; if (!due) { due = true; requestAnimationFrame(paint); } }
            if (x.done) meta.textContent = `${count(x.done.in)} tokens in, ${count(x.done.out)} out${x.done.guess ? ' (estimated)' : ''}, ${money(x.done.cost)}`;
          }
        }
        paint(); say.textContent = 'Answer ready';
      } catch (e) { if (got) paint(); if (e.name !== 'AbortError') { out.append(h('p', { class: 'danger-t' }, e.message)); if (!got) { text.value = t; chat = chat?.messages ? chat : null; } } else if (!got) out.remove(); say.textContent = ''; }
      stop = null; fill(send, icon('send')); send.title = 'Send'; send.setAttribute('aria-label', 'Send'); api('ai').then((i) => { info = i; bar(); }).catch(() => {});
    }
    fill(box, list, say, h('div', { class: 'ask' }, text, send, h('div', { class: 'below' }, pickM, meta)));
    list.scrollTop = 1e9; if (!isPhone()) text.focus();
  }
  async function choose(at, then) {
    const box2 = h('div', { class: 'stack' }, h('h2', {}, 'Model')); const m = menu(null, at, box2);
    const keep = (provider, model) => { use = { provider, model }; localStorage.setItem('praxel-ai', JSON.stringify(use)); m.hidePopover(); then(); };
    for (const p of info.providers) { const l = h('div', {}, h('p', { class: 'muted small' }, 'Loading')); box2.append(h('h3', {}, p.name), l); api(`ai/providers/${p.id}`).then((v) => fill(l, v.length ? v.slice(0, 200).map((x) => h('button', { type: 'button', class: 'line plain-btn', onclick: () => keep(p.id, x) }, h('span', { class: 'grow cut' }, x), x === use.model && p.id === use.provider && icon('check'))) : h('p', { class: 'muted small' }, 'It offers no models'))).catch((e) => fill(l, h('p', { class: 'danger-t small' }, e.message))); }
  }
  function edit(p) {
    const v = p || {}, kind = h('select', {}, KNOWN.map(([n, u]) => h('option', { value: u }, n))), name = h('input', { value: v.name || KNOWN[0][0], required: true, maxlength: 40 }), base = h('input', { type: 'url', value: v.base || KNOWN[0][1], required: true, spellcheck: false }), key = h('input', { type: 'password', autocomplete: 'off', placeholder: p ? 'Keep the saved key' : 'Not needed for Ollama' });
    const pi = h('input', { type: 'number', min: 0, step: 'any', value: String(v.price_in ?? 0) }), po = h('input', { type: 'number', min: 0, step: 'any', value: String(v.price_out ?? 0) });
    kind.onchange = () => { base.value = kind.value; name.value = KNOWN.find((x) => x[1] === kind.value)[0]; };
    dialog({ title: p ? `Change ${p.name}` : 'Add an AI service', body: [!p && field('Service', kind), field('Name', name), field('Address', base, 'Ends in /v1 for most services'), field('API key', key, 'Stored encrypted on your server'), field('Dollars for a million tokens in', pi, 'From the service\'s price list. Used only for the spending counter.'), field('Dollars for a million tokens out', po)], actions: [{ label: 'Save', main: true, run: async () => { await api('ai', { body: { id: v.id || '', name: name.value.trim(), base: base.value.trim(), key: key.value, model: v.model || '', price_in: +pi.value, price_out: +po.value } }); show(); } }] });
  }
  function usage() {
    const s = info.spent;
    fill(box, h('div', { class: 'pad stack' }, h('section', { class: 'stack' }, say(`${money(s.total)} this month`, s.budget ? `Chat stops at your limit of ${money(s.budget)}.` : 'There is no limit yet, so nothing stops a long month.', btn(s.budget ? 'Change the limit' : 'Set a monthly limit', () => { const i = h('input', { type: 'number', min: 0, step: 'any', value: String(s.budget), required: true, autofocus: true }); dialog({ title: 'Monthly limit', body: field('Dollars', i, 'Chat stops when this month reaches it. 0 means no limit.'), actions: [{ label: 'Save', main: true, run: async () => { await api('ai', { method: 'PUT', body: { budget: +i.value } }); show(); } }] }); })), s.budget > 0 && h('div', { class: `track ${s.total > s.budget * .9 ? 'hot' : ''}` }, h('i', { style: { '--v': Math.min(1, s.total / s.budget) } }))),
      s.models.length > 0 && h('section', { class: 'card' }, h('h2', {}, 'What it went on'), h('table', {}, h('thead', {}, h('tr', {}, h('th', {}, 'Model'), h('th', { class: 'r' }, 'Answers'), h('th', { class: 'r hide-s' }, 'Tokens in'), h('th', { class: 'r hide-s' }, 'Tokens out'), h('th', { class: 'r' }, 'Cost'))), h('tbody', {}, s.models.map((m) => h('tr', {}, h('td', {}, m.model), h('td', { class: 'r' }, String(m.calls)), h('td', { class: 'r hide-s' }, count(m.in)), h('td', { class: 'r hide-s' }, count(m.out)), h('td', { class: 'r' }, money(m.cost))))))),
      h('section', { class: 'card' }, h('h2', {}, 'Services'), info.providers.map((p) => h('div', { class: 'line' }, h('div', { class: 'grow' }, p.name, h('p', { class: 'cut' }, p.base)), ib('pencil', `Change ${p.name}`, () => edit(p)), ib('trash-2', `Remove ${p.name}`, () => confirm(`Remove ${p.name}?`, 'Its key is deleted from this server. Your chats stay.', 'Remove', async () => { await api(`ai/providers/${p.id}`, { method: 'DELETE' }); show(); })))), h('div', { class: 'under1' }, btn('Add a service', () => edit(), { icon: 'plus' }))),
      note('Costs are worked out from the prices you typed in, so check them against the service\'s own bill.')));
  }
  ctx.onpayload = (p) => { if (p.tab) { tab = p.tab; show(); } };
  ctx.onClose(() => stop?.abort());
  ctx.body.append(top, box); show();
} });
