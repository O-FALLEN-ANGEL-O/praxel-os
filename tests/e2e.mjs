// End-to-end check against a disposable server. It installs, breaks and removes things: never point it at a real one.
//   PASSWORD=... node tests/e2e.mjs http://localhost:7700 [group ...]
// tests/server.sh makes such a server in Docker and runs this on it.
import { readdirSync } from 'node:fs';
const [base = 'http://localhost:7700', ...only] = process.argv.slice(2), pw = process.env.PASSWORD;
let jar = '', key = '1', bad = 0, good = 0; const every = {};
const raw = (p, o = {}) => fetch(`${base}/api/${p}`, { ...o, headers: { ...every, cookie: jar, 'x-praxel': key, ...(o.json ? { 'content-type': 'application/json' } : {}), ...o.headers }, body: o.json ? JSON.stringify(o.json) : o.body, duplex: 'half' }).catch((e) => { throw new Error(`${p}: no answer, ${e.cause?.code || e.cause?.message || e.message}`); });
/** 504: Docker took longer than 15 seconds for an answer, as on a computer with too much to do. A question may be asked again, also when the line to the test server broke. Did PraxelOS itself go down, other checks say so. */
const api = async (p, o, again = 3) => { let r; try { r = await raw(p, o); } catch (e) { if (o?.method || !again || !/ECONNRESET/.test(e.message)) throw e; console.log(`     ${p}: the line broke, once more`); await new Promise((f) => setTimeout(f, 1000)); return api(p, o, again - 1); } const t = await r.text(); let j; try { j = JSON.parse(t); } catch { j = t; } if (r.status === 504 && !o?.method && again) { console.log(`     ${p} took too long, once more`); await new Promise((f) => setTimeout(f, 3000)); return api(p, o, again - 1); } if (!r.ok) throw Object.assign(new Error(`${p}: ${r.status} ${j.error || t}`), { status: r.status }); return j; };
const post = (p, json, method = 'POST') => api(p, { method, json });
const ok = (name, v, more = '') => { v ? good++ : bad++; console.log(`${v ? 'ok  ' : 'FAIL'} ${name}${v ? '' : ` ${typeof more === 'string' ? more : JSON.stringify(more)?.slice(0, 600)}`}`); };
const fails = async (name, status, f) => { try { const r = await f(); ok(name, r?.status === status, `got ${r?.status ?? 'success'}`); } catch (e) { ok(name, e.status === status, e.message); } };
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
/** A busy computer is slow, not broken: wait for the thing itself, up to 15 seconds. */
const until = async (f) => { for (let i = 0; i < 150 && !f(); i++) await wait(100); };
async function job(r, max = 240) { for (let i = 0; i < max * 2; i++) { const j = await api(`jobs/${r.job}?from=0`); if (j.status !== 'running') return j; await wait(500); } throw new Error('job took too long'); }
async function works(name, r) { const j = await job(await r); ok(name, j.status === 'done', j.lines.slice(-6).join('\n')); return j; }

/** Runs a line in a terminal on the server, without waiting for it. What comes back ends it. */
async function typed(line, where) { const { id } = await post('terminals', where), w = new WebSocket(wire(id), { headers: { cookie: jar, origin: base } }); await new Promise((r, no) => { w.onopen = r; w.onerror = () => no(new Error('no terminal')); }); w.send(Buffer.from(`${line}\n`)); return async () => { w.close(); await api(`terminals/${id}`, { method: 'DELETE' }); }; }
/** Runs a line in a terminal on the server and waits for what it says. */
async function said(line, max = 15) { const { id } = await post('terminals', { cwd: '/tmp' }), w = new WebSocket(wire(id), { headers: { cookie: jar, origin: base } }); let out = ''; w.binaryType = 'arraybuffer'; w.onmessage = (e) => { out += typeof e.data === 'string' ? e.data : Buffer.from(e.data); }; await new Promise((r, no) => { w.onopen = r; w.onerror = () => no(new Error('no terminal')); }); const mark = `end${id}`; w.send(JSON.stringify({ rows: 40, cols: 240 })); w.send(Buffer.from(`${line}; echo end""${id}\n`)); for (let i = 0; i < max * 10 && !out.includes(mark); i++) await wait(100); await api(`terminals/${id}`, { method: 'DELETE' }).catch(() => {}); return out; }
/** A server that an earlier run left behind. Each group only forgets its own, because they run side by side. */
const forget = async (name) => { for (const x of (await api('hosts')).hosts) if (x.name === name) await api(`hosts/${x.id}`, { method: 'DELETE' }); };
/** The state of an app is unknown while Docker does not answer in time. */
const known = async (f) => { let v; for (let i = 0; i < 20; i++) { v = await f(); if ((v?.state ?? v) !== 'unknown') break; await wait(1000); } return v; };
/** What is in a folder of the server. */
const inside = async (p) => { const l = await api(`files?path=${encodeURIComponent(p)}`); return l.items || l.entries; };
/** A folder goes for good, if it is there. */
const gone = async (p) => { const t = await post('files', { op: 'trash', paths: [p] }).catch(() => null); if (t) await post('files', { op: 'erase', paths: t.undo }); };
/** A large file that something keeps writing to, like a log. */
const BUSY = 'head -c 40000000 /dev/urandom > busy.log; while sleep .01; do echo more >> busy.log; done', grown = async (list) => { for (let i = 0; i < 200 && !((await list()).find((x) => x.name === 'busy.log')?.size > 4e7); i++) await wait(100); };

/** Two groups try out the settings of the server. They take turns. */
let last = Promise.resolve(); const inTurn = (f) => { const p = last.then(f); last = p.catch(() => {}); return p; };
/** This computer stands in for an AI service and a webhook. */
const { createServer } = await import('node:http'), where = process.env.HELPER || 'http://host.docker.internal';
const helper = (f) => new Promise((done) => { const s = createServer((q, r) => { let b = ''; q.setEncoding('utf8').on('data', (x) => { b += x; }).on('end', () => f(q, r, b)); }); s.listen(0, () => done(`${where}:${s.address().port}`)); });
const login = await raw('auth/login', { method: 'POST', json: { password: pw } });
jar = (login.headers.get('set-cookie') || '').split(';')[0];
if (!login.ok) { console.log('Cannot sign in', await login.text()); process.exit(1); }
({ key } = await login.json());
const me = (await api('info')).user, home = me === 'root' ? '/root' : `/home/${me}`; // ubuntu, opc on Oracle Linux, root on Debian
/** Where a terminal's socket is. A socket cannot send our header, so the key goes into the address. */
const wire = (id) => `${base.replace('http', 'ws')}/api/terminals/${id}/ws?k=${key}`;
const flags = login.headers.get('set-cookie');
// Runs alone, and only when named: it changes the password and puts it back.
async function account() {
  const { createHmac } = await import('node:crypto'), other = 'a-second-test-password', enter = (json) => raw('auth/login', { method: 'POST', json, headers: { cookie: '' } });
  const totp = (secret, step = 0) => { const bits = [...secret].map((c) => 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567'.indexOf(c).toString(2).padStart(5, '0')).join(''), key = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2))), t = Buffer.alloc(8); t.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + step)); const d = createHmac('sha1', key).update(t).digest(), o = d[19] & 15; return String((d.readUInt32BE(o) & 0x7fffffff) % 1e6).padStart(6, '0'); };
  await fails('short passwords are refused', 400, () => post('auth/password', { current: pw, password: 'short' }));
  const device = async (json) => { const r = await enter(json); return { cookie: (r.headers.get('set-cookie') || '').split(';')[0], 'x-praxel': (await r.json()).key }; }, second = await device({ password: pw }); ok('a second device signs in', (await raw('info', { headers: second })).ok);
  await post('auth/password', { current: pw, password: other }); ok('this device stays signed in', (await raw('info')).ok); await fails('other devices are signed out', 401, () => raw('info', { headers: second }));
  await fails('the old password stops working', 401, () => enter({ password: pw })); await post('auth/password', { current: other, password: pw });
  const { secret } = await api('auth/totp', { method: 'POST' });
  await fails('two-step needs a right code', 400, () => post('auth/totp/enable', { current: pw, code: '000000' })); const locked = async () => (await api('steps')).lock; ok('First steps sees no second lock yet', !(await locked()));
  await post('auth/totp/enable', { current: pw, code: totp(secret) }); const r = await enter({ password: pw }); ok('sign-in now asks for a code', (await r.json()).code_required && !r.headers.get('set-cookie')); ok('and works with one', (await enter({ password: pw, code: totp(secret, 1) })).ok || (await enter({ password: pw, code: totp(secret) })).ok);
  ok('First steps ticks off the second lock', await locked()); await post('auth/totp/disable', { current: pw }); ok('two-step can be turned off', (await enter({ password: pw })).ok); ok('then it is to do again', !(await locked()));
  // Two changes to the account at the same moment: neither may bring back what the other changed.
  const more = await api('auth/totp', { method: 'POST' }); await post('auth/totp/enable', { current: pw, code: totp(more.secret) });
  const [a, b] = await Promise.all([raw('auth/password', { method: 'POST', json: { current: pw, password: other } }), raw('auth/totp/disable', { method: 'POST', json: { current: pw } })]), now = await enter({ password: other }), says = await now.json();
  ok('a password that changes at the same moment as two-step stays changed', a.ok && now.ok, [a.status, b.status, says]); ok('and two-step is what the answer said', b.ok === !says.code_required, [b.status, says]);
  if (!b.ok) await post('auth/totp/disable', { current: other }); await post('auth/password', { current: other, password: pw });
  let last; for (let i = 0; i < 12 && last !== 429; i++) last = (await enter({ password: 'wrong-wrong-wrong' })).status; ok('guessing is slowed down', last === 429, String(last));
}
if (only.includes('account')) { await account().catch((e) => ok('account finished', false, e.stack)); console.log(`\n${good} passed, ${bad} failed`); process.exit(bad ? 1 : 0); }
/** Things are cut off in the middle here. This runs alone, and only when named "update". "update tables" runs one part of it. */
const sudo = me === 'root' ? '' : 'sudo ', calm = (f) => f().catch(() => null), up = async (path, body) => raw(`files/upload?${new URLSearchParams({ path, replace: '1' })}`, { method: 'POST', body });
const till = async (f, max = 60) => { for (const end = Date.now() + max * 1000; Date.now() < end; await wait(200)) if (await calm(f)) return true; return false; };
/** Only PraxelOS itself dies, as when memory runs out. What it started goes on. */
let crashes = 0; const crash = (first = '') => { crashes++; return typed(`${first}${sudo}systemctl kill --kill-who=main -s KILL praxel-os`, { cwd: '/tmp' }); };
const tidying = (what, over) => till(async () => (await api('jobs')).some((j) => j.title === `Tidy up after: ${what}` && (!over || j.status !== 'running'))), tidied = (what) => tidying(what, true);
const quiet = () => api('messages', { method: 'DELETE' }), news = async () => (await api('messages')).inbox.map((m) => m.title);
/** An app with so much data that something can be stopped in the middle. */
async function much() {
  const id = 'much-data', size = 1e8, place = `${(await api('info')).data}/backups/${id}`, all = () => api('containers'), helpers = async () => (await all()).filter((x) => x.name.startsWith('praxel-copy-')).map((x) => x.name);
  const state = async () => (await api('apps')).apps.find((a) => a.id === id)?.state, act = (action, file) => post(`apps/${id}`, { action, file }), touch = (name, action) => post('containers', { name, action });
  for (const x of await helpers()) await touch(x, 'remove'); if (await state()) await job(await act('erase')); await gone(place);
  const compose = 'services:\n  app:\n    image: alpine:3\n    init: true\n    command: ["sleep", "99999"]\n    volumes: ["data:/data"]\nvolumes:\n  data:\n'; await works('an app with much data runs', post('apps/custom', { name: 'Much data', compose, env: '', port: 9002, url: '', icon: 'package', colors: ['#112233', '#445566'] }, 'PUT'));
  const it = (await all()).find((x) => x.project === `praxel-${id}`).name, whole = async () => (await said(`docker exec ${it} stat -c size=%s /data/big`)).includes(`size=${size}`), files = async () => (await calm(() => inside(place))) || [];
  await said(`docker exec ${it} sh -c "head -c ${size} /dev/urandom > /data/big"`, 60); ok('it has its data', await whole());
  /** The container that packs or unpacks stands still until go(), or a fast computer is done too soon. The one that only looks at the archive does not count. */
  const hold = () => till(async () => { await touch((await helpers()).find((x) => !x.endsWith('-look')), 'pause'); return true; }, 30), go = async () => { for (const x of await helpers()) await touch(x, 'unpause'); };
  return { id, place, state, act, helpers, whole, files, hold, go, end: async () => { await works('the app is erased', act('erase')); await gone(place); } };
}
const CUT = {
  /** An app stands still while it is copied. It has to run again whatever happens meanwhile, and no half copy may stay.
   *  What packs it goes on after the crash, but slowly: a fast computer would have the whole copy before PraxelOS is back. */
  async copy() {
    const { id, state, act, helpers, files, hold, go, end } = await much(), half = () => till(async () => (await files()).some((x) => x.name.endsWith('.part') && x.size > 1e6), 30), offered = async () => (await api(`apps/${id}`)).backups.map((x) => x.file), none = async () => [...await files(), ...await helpers()].map((x) => x.name || x);
    let r = await act('backup'); ok('half a copy is there', await half()); await hold(); ok('the app stands still meanwhile', await state() === 'stopped', await state()); ok('that copy is not offered yet', !(await offered()).length, await offered()); await fails('the server does not restart in the middle of it', 409, () => post('power', { action: 'reboot' }));
    await go(); await api(`jobs/${r.job}`, { method: 'DELETE' }); r = await job(r); ok('a backup can be cancelled', r.status === 'cancelled', r); ok('then the app runs again', await state() === 'running', await state()); ok('and nothing of the backup stays', !(await none()).length, await none());
    await quiet(); await act('backup'); await half(); await hold(); const c = (await helpers())[0]; await crash(`docker update --cpus .05 ${c}; docker unpause ${c}; `); await tidied('Back up Much data'); ok('after a crash in the middle of a backup the app runs again', await state() === 'running', await state()); ok('nothing of that one stays either', !(await none()).length, await none()); ok('and a message says so', (await news()).includes('Not finished: Back up Much data'), await news());
    const j = await works('the next backup works', act('backup')); ok('and is offered', (await offered()).length === 1, j); await end();
  },
  /** An app has no files for a moment while they are put back. Until all are there it must not run: one that syncs would tell your other devices that the rest was deleted. */
  async back() {
    const { id, place, state, act, whole, files, hold, go, end } = await much(); await works('it is backed up', act('backup')); const file = (await files())[0].name;
    const well = async () => await state() === 'running' && await whole(), how = async () => [await state(), (await api('jobs'))[0]];
    let r = await act('restore', file); ok('its files are being put back', await hold()); ok('the app stands still meanwhile', await state() === 'stopped', await state());
    await api(`jobs/${r.job}`, { method: 'DELETE' }); await go(); r = await job(r); ok('a restore that is cancelled now still brings all of the data', await well(), [r.status, ...await how()]);
    await act('restore', file); await hold(); await crash(); ok('PraxelOS comes back after a crash in the middle of one', await tidying('Restore Much data')); ok('the app stays off as long as files are missing', !(await till(async () => await state() !== 'stopped', 3)), await how()); await go(); await tidied('Restore Much data'); ok('and runs again once they are there', await well(), await how());
    // This archive can be read from end to end but not unpacked: a file and a folder in it have the same name.
    await said(`cd /tmp && rm -rf e2e-odd && mkdir -p e2e-odd/a/_config e2e-odd/b/x && touch e2e-odd/a/_config/.env e2e-odd/a/x e2e-odd/b/x/y && tar cf e2e-odd/t -C /tmp/e2e-odd/a ./_config/.env ./x && tar rf e2e-odd/t -C /tmp/e2e-odd/b ./x/y && gzip -c e2e-odd/t > ${place}/${id}-1.tar.gz; rm -rf e2e-odd`);
    r = await job(await act('restore', `${id}-1.tar.gz`)); ok('when a restore fails halfway the app stays off', r.status === 'failed' && r.lines.some((l) => /^Some of its data is missing/.test(l)) && await state() === 'stopped', [await state(), r.status, r.lines.slice(-4)]);
    const a = await api(`apps/${id}`), says = []; for (const f of [...['start', 'restart', 'update', 'backup'].map((x) => () => act(x)), () => post(`apps/${id}`, { compose: a.compose, env: a.env, url: '' }, 'PUT')]) says.push(await f().then(() => 'it did', (e) => e.message)); ok('until then nobody starts, updates, copies or changes it', says.every((x) => /409 .*missing/.test(x)), says);
    await works('a good copy puts that right', act('restore', file)); ok('and it runs with all of its data', await well(), await how()); await end();
  },
  /** What packs a folder goes on without PraxelOS. It must not fill the disk with a copy that was given up. The backups are behind a link here, as on a second disk. */
  async folder() {
    const all = `${(await api('info')).data}/backups`, [away, big] = [`${home}/e2e-away`, `${home}/e2e-big`], halves = async () => (await inside((await inside(all)).find((x) => x.name.includes('e2e-big')).path)).filter((x) => !x.name.endsWith('.gz'));
    await said(`mkdir -p ${big} && head -c 300000000 /dev/urandom > ${big}/x; mv ${all} ${away} && ln -s ${away} ${all}`, 60); await quiet();
    await post('backups', { action: 'backup', kind: 'folder', target: big }); ok('half a copy of a folder is there', await till(async () => (await halves()).some((x) => x.size > 1e6), 30)); await crash(); ok('a message says that it did not finish', await till(async () => (await news()).includes(`Not finished: Back up ${big}`)), await calm(news));
    const rest = await calm(halves), busy = /gzip=(\d+)/.exec(await said('echo gzip=$(pgrep -xc gzip)'))?.[1]; ok('nothing of it stays', rest?.length === 0, rest); ok('and nobody goes on writing it', busy === '0', `gzip runs ${busy} times`); await said(`rm ${all} && mv ${away} ${all} && rm -rf ${big} ${all}/*e2e-big*`);
  },
  /** A database that is put back drops its old tables first. Cancelled halfway it has all of them, never some. */
  async tables() {
    const target = 'e2e-db', many = 100000, sql = (q) => said(`docker exec ${target} psql -U postgres -Atc "${q}"`, 60), rows = async () => +/rows=(\d+)/.exec(await sql("select 'rows=' || count(*) from e2e_much"))?.[1], act = (action, file) => post('backups', { action, kind: 'database', target, file });
    await sql(`drop table if exists e2e_much; create table e2e_much as select i, repeat(md5(i::text), 32) as body from generate_series(1, ${many}) i`); ok('a database with much in it', await rows() === many);
    await works('is backed up', act('backup')); const { file } = (await api('backups')).places.find((x) => x.place.includes(target)).copies[0], r = await act('restore', file), far = 'select coalesce(max(bytes_processed), 0) > 2e7 from pg_stat_progress_copy';
    ok('it is being put back', /far=t/.test(await said(`for i in $(seq 99); do far=$(docker exec ${target} psql -U postgres -Atc '${far}'); [ "$far" != t ] || break; done; echo far=$far`, 40))); await api(`jobs/${r.job}`, { method: 'DELETE' }); const j = await job(r), left = await rows(); ok('a database restore that is cancelled now still brings all of it', left === many, `${left} of ${many} rows, the job is ${j.status}`);
    await sql('drop table e2e_much'); await act('delete', file);
  },
  /** What was still to tidy up is not forgotten when PraxelOS stops again before that is done. */
  async lost() {
    const { data } = await api('info'), list = `${data}/under-way.json`, at = '/tmp/e2e-lost', what = 'Back up Something', left = [{ title: what, app: null, undo: [['sleep', '4']], always: [['sh', '-c', `sleep 4; echo x > ${at}.did`]] }]; await quiet();
    await up(`${at}.sh`, `rm -f ${at}.did\nsystemctl stop praxel-os; echo '${JSON.stringify(left)}' > ${list}; chown ${me}: ${list}; systemctl start praxel-os; sleep 2\nsystemctl restart praxel-os # while it does the first of the two\nsleep 6.5; systemctl kill --kill-who=main -s KILL praxel-os # and now the second\n`);
    await typed(`${sudo}systemd-run --collect --quiet bash ${at}.sh`, { cwd: '/tmp' }); await wait(9000); ok('what was left to do is done in the end', await tidied(what) && (await inside('/tmp')).some((x) => x.name === 'e2e-lost.did')); ok('and is off the list', await till(async () => !(await inside(data)).some((x) => x.path === list), 5));
    const l = (await news()).filter((x) => x.includes(what)); ok('one message says so, by its name', l.length === 1 && l[0] === `Not finished: ${what}`, l);
  },
  /** PraxelOS is updated from its own Terminal, which closes with the old version. tests/server.sh leaves the installer in /kit. */
  async renew() {
    const name = `up${Date.now() % 1e6}`, kept = async () => (await api('terminals/saved')).some((x) => x.name === name), half = (l) => l.filter((n) => /^praxel-os\./.test(n)), halves = async () => (await inside(home)).filter((x) => x.name.startsWith('.praxel-upload-')).map((x) => x.path);
    await post('terminals', { keep: name }); await till(kept, 5); ok('a terminal is kept', await kept());
    up(`${home}/e2e-cut.bin`, new ReadableStream({ async pull(c) { await wait(200); c.enqueue(new Uint8Array(65536)); } })).catch(() => {}); ok('a long upload is under way', await till(async () => (await halves()).length, 5));
    await typed(`${sudo}bash /kit/install.sh`, { cwd: '/tmp' }); ok('the new version starts, and this device is still signed in', await till(async () => !(await api('terminals')).length, 240)); ok('the kept terminal goes on', await calm(kept));
    let l = ['?']; await till(async () => { l = (await inside('/usr/local/bin')).map((x) => x.name); return !half(l).length; }); ok('the installer finishes, although its own window is gone', l.includes('praxel-os') && !half(l).length, l); const rest = await halves(); ok('and of the upload it cut off nothing stays', !rest.length, rest); for (const p of rest) await gone(p); await said(`tmux -L praxel kill-session -t ${name}`);
  },
};
/** Mistakes inside the program end one request, and only its log tells. */
const mistakes = async () => { const l = (await said(`${sudo}journalctl -u praxel-os -o cat --no-pager | grep -a 'panicked at' | tail -5`)).match(/panicked at \S+:\d+.*/g); ok('its log tells of no mistake in the program', !l, l); };
if (only.includes('update')) {
  every.connection = 'close'; const some = Object.keys(CUT).filter((k) => only.includes(k)), times = async () => +/Restarts=(\d+)/.exec(await said('systemctl show praxel-os -p NRestarts'))?.[1];
  for (const [k, f] of Object.entries(CUT)) if (!some.length || some.includes(k)) { crashes = 0; const n = await times(); await f().catch((e) => ok(`${k} finished`, false, e.stack)); if (k !== 'lost' && k !== 'renew') { const more = await times() - n; ok('PraxelOS went down only when it was told to', more === crashes, `${more} times, not ${crashes}`); } }
  await mistakes(); console.log(`\n${good} passed, ${bad} failed`); process.exit(bad ? 1 : 0);
}
const G = {
  async guard() {
    ok('cookie is HttpOnly and SameSite', /HttpOnly/i.test(flags) && /SameSite=(Strict|Lax)/i.test(flags), flags);
    for (const p of ['info', 'files?path=/', 'apps', 'terminals', 'prefs', 'pictures', 'icons', 'jobs', 'hosts', 'cron']) await fails(`${p} needs sign-in`, 401, () => raw(p, { headers: { cookie: '' } }));
    await fails('changes need the PraxelOS header', 403, () => fetch(`${base}/api/power`, { method: 'POST', headers: { cookie: jar, 'content-type': 'application/json' }, body: '{"action":"nothing"}' }));
    await fails('another website cannot make changes', 403, () => raw('power', { method: 'POST', json: { action: 'nothing' }, headers: { origin: 'https://evil.example' } }));
    await fails('a second setup is refused', 409, () => raw('auth/setup', { method: 'POST', json: { code: 'x', password: 'another-long-one' } }));
    await fails('path tricks are refused by the page server', 404, () => fetch(`${base}/..%2f..%2fetc/passwd`));
    await fails('power rejects unknown actions', 400, () => post('power', { action: 'nothing' }));
  },
  async files() {
    const d = `${home}/e2e-${Date.now()}`, n = d.split('/').pop();
    await post('files', { op: 'mkdir', to: home, name: n });
    const names = ['héllo wörld.txt', "it's $(id) `x`;&.txt", '-rf'];
    for (const f of names) await post('files', { op: 'touch', to: d, name: f });
    let l = await api(`files?path=${encodeURIComponent(d)}`); const has = (x) => (l.items || l.entries || l).some((i) => i.name === x);
    ok('odd names are kept exactly', names.every(has), l);
    const f = `${d}/${names[0]}`, q = `files/text?path=${encodeURIComponent(f)}`; let t = await api(q);
    const s = await post('files/text', { path: f, text: 'one\ntwo\n', stamp: t.stamp }, 'PUT'); ok('text is saved', (await api(q)).text === 'one\ntwo\n', s);
    await fails('an older copy cannot overwrite', 409, () => post('files/text', { path: f, text: 'old', stamp: t.stamp }, 'PUT'));
    const big = Buffer.alloc(3e7, 'praxel'); const up = await raw(`files/upload?${new URLSearchParams({ path: `${d}/big.bin` })}`, { method: 'POST', body: big }); ok('30 MB upload', up.ok, await up.text());
    const part = await raw(`files/raw?path=${encodeURIComponent(`${d}/big.bin`)}`, { headers: { range: 'bytes=6-11' } }); await fails('an upload cannot replace by accident', 409, () => raw(`files/upload?${new URLSearchParams({ path: `${d}/big.bin` })}`, { method: 'POST', body: big }));
    ok('partial download', part.status === 206 && (await part.text()) === 'praxel');
    await post('files', { op: 'compress', paths: names.map((x) => `${d}/${x}`), name: 'pack' });
    await post('files', { op: 'extract', paths: [`${d}/pack.tar.gz`] }); l = await api(`files?path=${encodeURIComponent(`${d}/pack`)}`); ok('compress and extract', names.every(has), l);
    await post('files', { op: 'copy', paths: [f], to: d }); l = await api(`files?path=${encodeURIComponent(d)}`); ok('copies get a number', has('héllo wörld 2.txt'), l);
    const r = await post('files', { op: 'trash', paths: [f] }); l = await api(`files?path=${encodeURIComponent(d)}`); ok('trash removes it', !has(names[0]));
    await post('files', { op: 'restore', paths: r.undo || r.ids }); l = await api(`files?path=${encodeURIComponent(d)}`); ok('restore brings it back', has(names[0]));
    ok('search finds it', JSON.stringify(await api(`files/search?${new URLSearchParams({ path: home, q: 'wörld' })}`)).includes('wörld'));
    await fails('system folders cannot be trashed', 403, () => post('files', { op: 'trash', paths: ['/etc'] }));
    // Root may read everything, so nothing is private to it.
    if (me !== 'root') await fails('files stay private to the user', 403, () => raw('files/raw?path=/etc/shadow'));
    await fails('names cannot leave the folder', 400, () => post('files', { op: 'touch', to: d, name: '../x' }));
    if (me !== 'root') { await post('files', { op: 'chmod', paths: [`${d}/big.bin`], name: '000' }); await fails('what cannot be read is not packed', 502, () => post('files', { op: 'compress', paths: [`${d}/big.bin`], name: 'half' })); l = await api(`files?path=${encodeURIComponent(d)}`); ok('and no half archive stays', !has('half.tar.gz'), l); }
    const last = await post('files', { op: 'trash', paths: [d] }); await post('files', { op: 'erase', paths: last.undo || last.ids });
  },
  async pages() {
    const get = async (p, h = {}) => { const r = await fetch(base + p, { headers: h }); return { status: r.status, h: r.headers, text: await r.text() }; }, home = await get('/'), build = /\/v\/([0-9a-f]{12})\//.exec(home.text)?.[1]; ok('the desktop loads its files by version', !!build && !/="\/(js|css|fonts)\//.test(home.text), home.text.slice(0, 300));
    const js = await get(`/v/${build}/js/main.js`), old = await get('/v/000000000000/js/main.js'), again = await get('/js/main.js', { 'if-none-match': js.h.get('etag') }); ok('a versioned file is kept for good', /immutable/.test(js.h.get('cache-control')) && js.h.get('content-encoding') === 'gzip', js.h.get('cache-control')); ok('an old version is not', old.status === 200 && old.h.get('cache-control') === 'no-cache'); ok('an unchanged file is not sent again', again.status === 304);
    const refs = [...new Set([...home.text.matchAll(/(?:src|href)="(\/[^"#]+)"/g)].map((m) => m[1]))], gone = []; for (const r of refs) { const x = await get(r); if (x.status !== 200) gone.push(`${r} ${x.status}`); } ok('every file the page names is there', refs.length > 3 && !gone.length, gone);
    const lost = await get('/nothing-here'), away = await get('/offline.html'), sign = await get('/api/files?path=/', { 'sec-fetch-dest': 'document' }), call = await get('/api/nothing-here', { cookie: jar, 'x-praxel': key }); ok('a lost address gets a page of its own', lost.status === 404 && lost.text.includes('There is nothing at this address') && !lost.text.includes('{{')); ok('so does a server that is away', away.status === 200 && away.text.includes('Your server is not answering') && !away.text.includes('{{')); ok('and a link opened without signing in', sign.status === 401 && sign.text.includes('Sign in to open this')); ok('a missing call answers in words', call.status === 404 && JSON.parse(call.text).error === 'There is no such call', call.text);
  },
  async pictures() {
    const s = await api('scenes'); ok('has scenes to choose from', s.length >= 4 && s.every((x) => x.id && x.name), s); const see = async (p, o) => { const r = await raw(p, o), b = Buffer.from(await r.arrayBuffer()); return { ok: r.ok, status: r.status, type: r.headers.get('content-type'), b, w: b.length > 24 && b.readUInt32BE(16), h: b.length > 24 && b.readUInt32BE(20) }; };
    for (const x of s) { const p = await see(`scene/${x.id}?hour=dusk&seed=9&w=640&h=384`); ok(`draws ${x.id}`, p.ok && p.type === 'image/png' && p.w === 640 && p.h === 384 && p.b.length > 4000, [p.status, p.type, p.w, p.h, p.b.length]); }
    const pic = (await see('scene/harbour?hour=day&seed=4&w=640&h=384')).b, { id } = await api('pictures', { method: 'POST', body: pic, headers: { 'content-type': 'image/png' } }), back = await see(`pictures/${id}`); ok('keeps your own picture unchanged', back.b.equals(pic) && back.type === 'image/png', back.type); ok('and lists it', (await api('pictures')).some((x) => x.id === id)); await api(`pictures/${id}`, { method: 'DELETE' }); ok('and forgets it', (await see(`pictures/${id}`)).status === 404); await fails('a web page is not a picture', 400, () => raw('pictures', { method: 'POST', body: '<script>', headers: { 'content-type': 'image/png' } }));
    await inTurn(async () => { const stranger = (p) => see(p, { headers: { cookie: '', 'x-praxel': '1' } }), { rev: _, ...was } = await api('prefs'); await post('prefs', { ...was, wallpaper: { kind: 'scene', id: 'harbour', seed: 4, hour: 'auto', dim: 0 } }, 'PUT'); ok('the sign-in page shows your wallpaper', (await stranger('scene/harbour?hour=day&seed=4&w=1366&h=768')).ok); ok('and draws nothing else for strangers', (await stranger('scene/harbour?hour=day&seed=5&w=1366&h=768')).status === 401); await post('prefs', was, 'PUT'); });
  },
  look: () => inTurn(async () => {
    const { rev: _, ...was } = await api('prefs'), door = async () => (await fetch(`${base}/api/public`)).json(), set = (v) => post('prefs', v, 'PUT');
    await set({ ...was, name: 'Test rig', os: 'mac', theme: 'slate', owner: 'Someone', links: [{ id: 'l1', name: 'My diary', url: 'https://diary.example' }], wallpaper: { kind: 'scene', id: 'swell', seed: 1, hour: 'theme', dim: 0 } });
    const a = await api('prefs'); ok('the server keeps the look', a.os === 'mac' && a.theme === 'slate' && a.wallpaper.id === 'swell', a);
    const p = await door(); ok('the sign-in page wears it', p.os === 'mac' && p.theme === 'slate' && p.name === 'Test rig' && p.wallpaper?.id === 'swell', p); ok('and shows nothing else of yours', !/Someone|diary/i.test(JSON.stringify(p)), p);
    await fails('a list is no settings file', 400, () => set([1])); ok('a refused change leaves the look alone', (await api('prefs')).os === 'mac');
    // Two devices with the same settings open: neither undoes what the other did.
    const mine = await api('prefs'), r = await set({ ...mine, owner: 'The phone' }), now = await api('prefs'); ok('every change gives the settings a new number', r.rev > mine.rev && now.rev === r.rev, [mine.rev, r.rev, now.rev]); ok('an open page hears of it', (await api('metrics')).rev === r.rev);
    await fails('a save that does not know of it is refused', 409, () => set({ ...mine, owner: 'An old page' })); ok('and changes nothing', (await api('prefs')).owner === 'The phone');
    const ten = await Promise.all([...Array(10).keys()].map((i) => raw('prefs', { method: 'PUT', json: { ...now, owner: `Device ${i}` } }).then((x) => x.status))); ok('of ten that save at the same moment one counts, and nine look again', ten.filter((s) => s === 200).length === 1 && ten.filter((s) => s === 409).length === 9, ten);
    await set(was); const { rev: __, ...back } = await api('prefs'); ok('and it goes back', JSON.stringify(back) === JSON.stringify(was));
  }),
  async icons() {
    const { deflateRawSync, crc32 } = await import('node:zlib'), { readFileSync } = await import('node:fs');
    const zip = (files) => { const parts = [], dir = []; let at = 0; for (const [name, data] of files) { const n = Buffer.from(name), d = Buffer.from(data), c = deflateRawSync(d), h = Buffer.alloc(30), e = Buffer.alloc(46); h.writeUInt32LE(0x04034b50, 0); h.writeUInt16LE(20, 4); h.writeUInt16LE(8, 8); h.writeUInt32LE(crc32(d), 14); h.writeUInt32LE(c.length, 18); h.writeUInt32LE(d.length, 22); h.writeUInt16LE(n.length, 26); e.writeUInt32LE(0x02014b50, 0); h.copy(e, 6, 4, 30); e.writeUInt32LE(at, 42); parts.push(h, n, c); dir.push(e, n); at += 30 + n.length + c.length; } const d = Buffer.concat(dir), end = Buffer.alloc(22); end.writeUInt32LE(0x06054b50, 0); end.writeUInt16LE(files.length, 8); end.writeUInt16LE(files.length, 10); end.writeUInt32LE(d.length, 12); end.writeUInt32LE(at, 16); return Buffer.concat([...parts, d, end]); };
    const send = async (name, body, own) => { const r = await raw(`icons?${new URLSearchParams({ name, ...(own && { own: '1' }) })}`, { method: 'POST', body }), j = await r.json(); if (!r.ok) throw Object.assign(new Error(`${r.status} ${j.error}`), { status: r.status }); return j; }, sign = (d) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="${d}"/></svg>`;
    for (const s of (await api('icons')).sets) await api(`icons/${s.id}`, { method: 'DELETE' });
    const names = ['folder', 'terminal', 'settings', 'movie', 'music_note', 'cloud', 'store', 'backup', 'book'], { set, from } = await send('Harbour-icons-1.2.zip', zip(names.flatMap((n, i) => [[`icons/filled/${n}.svg`, sign(`M${i} 1h9v9z`)], [`icons/outlined/${n}.svg`, sign(`M${i} 2h9v9z`)]])));
    ok('a pack with two styles is read', set.name === 'Harbour icons' && set.count === 18 && set.styles.length === 2 && from === 0, set);
    const want = [{ id: 'files', name: 'Files', sign: 'folder' }, { id: 'terminal', name: 'Terminal', sign: 'terminal' }, { id: 'app-jellyfin', name: 'Films', sign: 'clapperboard' }, { id: 'l-1', name: 'Tide tables', sign: 'globe', url: 'https://tides.example' }], dress = (id, style = '') => post(`icons/${id}`, { style, want });
    const a = await dress(set.id, 'filled'), b = await dress(set.id, 'outlined'), d = (r, id) => r.shapes[r.icons[id]?.[0]]?.[0]?.d; ok('every app gets the icon that fits', d(a, 'files') === 'M0 1h9v9z' && d(a, 'terminal') === 'M1 1h9v9z' && d(a, 'app-jellyfin') === 'M3 1h9v9z' && !a.icons['l-1'], a); ok('in the style you choose', d(b, 'files') === 'M0 2h9v9z', b);
    const pic = await raw(`icons/${set.id}/${a.icons.files[0]}`); ok('an icon is a picture the browser may keep', pic.headers.get('content-type') === 'image/svg+xml' && /immutable/.test(pic.headers.get('cache-control')) && (await pic.text()).includes('M0 1h9v9z')); const f = await api(`icons/${set.id}/find?q=mus&style=outlined`); ok('icons can be searched', f.total === 1 && f.icons[0][1] === 'music note', f);
    const file = readFileSync(new URL('pack.apk', import.meta.url)), droid = await send('round_1.4_apkpure.com.apk', file), c = await dress(droid.set.id); ok('an Android icon pack is read', droid.set.name === 'Round pack' && droid.set.count === 20 && c.dress.back?.length === 2 && c.dress.upon != null, droid);
    ok('and its icons find their apps', c.icons.files?.[1] === 1 && c.icons.terminal?.[1] === 1 && c.icons['app-jellyfin']?.[1] === 1 && !c.icons['l-1'], c.icons); const p = await raw(`icons/${droid.set.id}/${c.icons.files[0]}`), png = Buffer.from(await p.arrayBuffer()); ok('its pictures stay as they are', p.headers.get('content-type') === 'image/png' && png.readUInt32BE(16) === 96 && png.length > 500, png.length);
    const one = await send('heart.svg', sign('M5 5h2v2z'), true), two = await send('My logo.png', png, true); ok('single icons of your own share one set', one.set.own && two.set.id === one.set.id && two.from === one.from + 1 && two.set.count === 2, two); const own = await post(`icons/${one.set.id}`, { pick: [one.from, two.from] }); ok('and an earlier one keeps its number', own.shapes[one.from]?.[0]?.d === 'M5 5h2v2z' && !own.shapes[two.from], own);
    await fails('a text is no icon pack', 400, () => send('notes.txt', 'hello')); await fails('nor is an empty file', 400, () => send('a.zip', '')); await fails('nor an archive without icons', 400, () => send('a.zip', zip([['readme.md', 'hello']]))); await fails('a pack that broke off is refused', 400, () => send('a.apk', file.subarray(0, 40000)));
    ok('a failed file leaves nothing behind', (await api('icons')).sets.length === 3); await api(`icons/${set.id}`, { method: 'DELETE' }); await fails('a removed pack is gone', 404, () => raw(`icons/${set.id}/0`)); await fails('and cannot be removed twice', 404, () => raw(`icons/${set.id}`, { method: 'DELETE' })); for (const id of [droid.set.id, one.set.id]) await api(`icons/${id}`, { method: 'DELETE' }); ok('all of them can go', (await api('icons')).sets.length === 0);
  },
  async terminal() {
    const { id } = await post('terminals', { cwd: '/tmp' }), parts = []; let out = '';
    const open = (h = {}) => new Promise((res, rej) => { const w = new WebSocket(wire(id), { headers: { cookie: jar, origin: base, ...h } }); w.binaryType = 'arraybuffer'; w.onopen = () => res(w); w.onerror = () => rej(new Error('refused')); w.onmessage = (e) => { parts.push(typeof e.data === 'string' ? e.data : Buffer.from(e.data).toString()); out += parts.at(-1); }; });
    await open({ origin: 'https://evil.example' }).then(() => ok('another website cannot open a terminal', false), () => ok('another website cannot open a terminal', true));
    await open({ cookie: '' }).then(() => ok('terminal needs sign-in', false), () => ok('terminal needs sign-in', true));
    let w = await open(); w.send(JSON.stringify({ rows: 33, cols: 101 })); await wait(300); w.send(Buffer.from('stty size; pwd; echo ma""rk\n')); await until(() => /\nmark/.test(out));
    ok('terminal runs commands at the right size', /33 101/.test(out) && /\/tmp/.test(out) && /mark/.test(out), out);
    w.send(Buffer.from('sleep 1; echo la""ter\n')); await until(() => /la""ter/.test(out)); w.close(); out = ''; parts.length = 0; await wait(1600); w = await open(); await until(() => /[\r\n]later/.test(out)); ok('terminal survives a lost connection', /mark/.test(out), out);
    ok('what was on the screen before is told apart from what is new', parts[0] === '{"old":true}' && /\nmark/.test(parts[1]) && !/[\r\n]later/.test(parts[1]) && /(^|[\r\n])later/.test(parts.slice(2).join('')), parts);
    w.send(Buffer.from('exit\n')); await until(() => /ended/.test(out)); await wait(200); ok('ending the shell closes it', /ended/.test(out) && !(await api('terminals')).some((t) => t.id === id), out.slice(-200));
  },
  async system() {
    const i = await api('info'); ok('server details', i.hostname && i.os && i.user === me, i);
    // Settings, About puts it into a line for the Terminal. Only a program made by deploy/release.sh has one.
    ok('where the next version comes from is an address and nothing else', i.installer == null || /^https?:\/\/[\w.~:/%@+-]+\/install\.sh$/.test(i.installer), i.installer);
    const m = await api('metrics'); ok('live numbers', m.mem.total > 0 && m.now.cpu !== undefined, m); ok('an open page can tell that PraxelOS was updated', !!i.version && m.version === i.version && (await (await fetch(`${base}/`)).text()).includes(`/v/${m.build}/`), [m.version, i.version]); ok('history', (await api('metrics/recent')).length !== 0);
    ok('processes', JSON.stringify(await api('processes')).includes('praxel-os'));
    const s = await api('services'), cron = s.some((x) => x.name === 'crond.service') ? 'crond.service' : 'cron.service', runs = () => till(async () => (await api('services')).find((x) => x.name === cron).active === 'active', 10); ok('services', await runs(), s.filter((x) => x.name === cron)); // with patience: another group sets the time zone, and that starts it anew
    await post('services', { name: cron, action: 'stop' }); ok('stop a service', (await api('services')).find((x) => x.name === cron).active !== 'active');
    await post('services', { name: cron, action: 'start' }); ok('start a service', await runs());
    await fails('the web desktop cannot stop itself', 409, () => post('services', { name: 'praxel-os.service', action: 'stop' }));
    await fails('service names cannot be flags', 400, () => post('services', { name: '--all', action: 'stop' }));
    ok('logs', (await api('logs?unit=' + cron)).text.length > 0);
    const old = (await api('cron')).text; await post('cron', { text: '0 3 * * * /bin/true\n' }, 'PUT'); ok('schedule is saved', (await api('cron')).text.includes('/bin/true')); await fails('a schedule changed elsewhere is not written over', 409, () => post('cron', { text: '', was: old + '# mine' }, 'PUT'));
    await fails('a broken schedule is refused', 400, () => post('cron', { text: 'not a schedule\n' }, 'PUT')); await post('cron', { text: old }, 'PUT');
    ok('alerts', Array.isArray(await api('alerts'))); ok('activity log', JSON.stringify(await api('activity')).includes('cron'));
  },
  async network() {
    let n = await api('network'); ok('lists ports and rules', !n.ports_error && !n.rules_error && n.ports.some((p) => p.port === 7700), n);
    await post('network', { port: 8443, proto: 'tcp', open: true }); n = await api('network'); ok('opens a port', n.rules.some((r) => +r.port === 8443), n.rules);
    await post('network', { port: 8443, proto: 'tcp', open: false }); n = await api('network'); ok('closes a port', !n.rules.some((r) => +r.port === 8443), n.rules);
    await fails('SSH cannot be closed', 409, () => post('network', { port: 22, proto: 'tcp', open: false }));
  },
  async updates() { await works('checks for updates', post('updates', { action: 'refresh' })); const u = await api('updates'); ok('lists updates', Array.isArray(u.packages), u); },
  async hosts() {
    await api('hosts/key', { method: 'POST' }).catch((e) => { if (e.status !== 409) throw e; }); const { key } = await api('hosts'); ok('makes a key', /^ssh-ed25519 /.test(key), key);
    await post('files', { op: 'mkdir', to: home, name: '.ssh' }).catch(() => {}); await post('files', { op: 'touch', to: `${home}/.ssh`, name: 'authorized_keys' }).catch(() => {});
    const p = `${home}/.ssh/authorized_keys`, t = await api(`files/text?path=${p}`); if (!t.text.includes(key.trim())) await post('files/text', { path: p, text: `${t.text.trim()}\n${key.trim()}\n`.trimStart(), stamp: t.stamp }, 'PUT'); await post('files', { op: 'chmod', paths: [p], name: '600' });
    await fails('addresses cannot be flags', 400, () => post('hosts', { name: 'x', user: me, host: '-oProxyCommand=id', port: 22 }));
    await post('hosts', { name: 'e2e', user: me, host: '127.0.0.1', port: 22 }); const h = (await api('hosts')).hosts.find((x) => x.name === 'e2e');
    const s = await api(`hosts/${h.id}`); ok('reads another server over SSH', s.cores > 0 && s.disk >= 0, s); await api(`hosts/${h.id}`, { method: 'DELETE' });
  },
  async apps() {
    const st = await api('store'), there = readdirSync(new URL('../catalog', import.meta.url)).length; ok('every app of the catalog is in the store', st.length === there && there > 20, [st.length, there]);
    // One of your own: a folder in the catalog, as the README says. `like` borrows a drawing of PraxelOS.
    const at = `${(await api('info')).data}/catalog`, own1 = 'e2e-notes', send = (name, text) => raw(`files/upload?${new URLSearchParams({ path: `${at}/${own1}/${name}`, replace: '1' })}`, { method: 'POST', body: text }), listed = async (p) => { const l = await api(p); return (l.apps || l).find((a) => a.id === own1); }; await gone(`${at}/${own1}`); await post('files', { op: 'mkdir', to: at, name: own1 });
    await send('app.json', JSON.stringify({ name: 'E2E notes', tagline: 'Made by the tests', category: 'Custom', icon: 'package', colors: ['#112233', '#445566'], like: 'typewriter', port: 9003 })); await send('compose.yaml', 'services:\n  app:\n    image: nginx:alpine\n    ports: ["${BIND}:${PORT}:80"]\n'); const one = await listed('store'); ok('a folder of your own is in the store, with the drawing it asks for', one?.name === 'E2E notes' && one.like === 'typewriter' && one.fits, one);
    if (await listed('apps')) await job(await post(`apps/${own1}`, { action: 'erase' })); await works('and can be installed', post('apps', { id: own1, port: 9003, bind: '127.0.0.1', url: '', values: {} })); const two = await known(() => listed('apps')); ok('the drawing stays with it', two?.like === 'typewriter' && two.state === 'running', two); ok('First steps ticks off the first app', (await api('steps')).app);
    await works('it is erased', post(`apps/${own1}`, { action: 'erase' })); await gone(`${at}/${own1}`); ok('and without its folder it leaves the store', !(await listed('store'))); const some = (await api('apps')).apps.length; ok('First steps counts only what is installed', (await api('steps')).app === some > 0, some);
    if ((await api('apps')).apps.some((a) => a.id === 'memos')) await job(await post('apps/memos', { action: 'erase' }));
    await works('installs an app', post('apps', { id: 'memos', port: 5230, bind: '127.0.0.1', url: '', values: {} }));
    const state = () => known(async () => (await api('apps')).apps.find((a) => a.id === 'memos')?.state); ok('it is running', await state() === 'running', await state());
    const now = await api('apps'), quick = await api('apps?last=1'); ok('the quick list, for a desktop that opens, says the same', JSON.stringify(quick) === JSON.stringify(now) && now.apps.length > 0, quick);
    await fails('cannot install twice', 409, () => post('apps', { id: 'memos', port: 5231, bind: '127.0.0.1', url: '', values: {} }));
    await works('backs up', post('apps/memos', { action: 'backup' })); const b = (await api('apps/memos')).backups; ok('backup is listed', b.length > 0 && b[0].size > 100, b);
    await works('stops', post('apps/memos', { action: 'stop' })); ok('it is stopped', await state() === 'stopped', await state());
    await works('backs up while it is off', post('apps/memos', { action: 'backup' })); ok('and stays off, as you left it', await state() === 'stopped', await state());
    await works('starts', post('apps/memos', { action: 'start' })); await works('restores', post('apps/memos', { action: 'restore', file: b[0].file })); ok('runs after restore', await state() === 'running', await state());
    const c = (await api('containers')).find((x) => x.name.includes('memos')); ok('container is listed', !!c); ok('container log', (await api(`containers/${c.name}/logs`)).text !== undefined);
    const inside = await post('terminals', { container: c.name }); ok('terminal inside a container', inside.id); await api(`terminals/${inside.id}`, { method: 'DELETE' });
    await works('uninstalls and keeps data', post('apps/memos', { action: 'uninstall' })); ok('data is kept', (await api('store')).find((a) => a.id === 'memos').kept);
    await works('installs again', post('apps', { id: 'memos', port: 5230, bind: '127.0.0.1', url: '', values: {} })); await works('erases', post('apps/memos', { action: 'erase' })); ok('it is gone', await state() === undefined);
    const own = await post('apps/custom', { name: 'My Site', compose: 'services:\n  app:\n    image: nginx:alpine\n    ports: ["127.0.0.1:9001:80"]\n', env: '', port: 9001, url: '', icon: 'package', colors: ['#112233', '#445566'] }, 'PUT'); ok('your own app gets a name for its icon', own.id === 'my-site', own); await works('runs your own compose file', own);
    ok('custom app runs', (await api('apps')).apps.find((a) => a.id === 'my-site')?.state === 'running'); await works('custom app erased', post('apps/my-site', { action: 'erase' }));
  },
  // The groups below need `sudo bash tests/prepare.sh` on the test server, and HELPER: this computer as that server sees it.
  /** An app of your own as most projects print it: its files lie in ./data beside the Compose file, and belong to an account that only exists in its container. */
  async own() {
    const { data } = await api('info'), id = 'e2e-own', at = `${data}/apps/${id}`, copies = `${data}/backups/${id}`, act = (action, file) => post(`apps/${id}`, { action, file }), run = (line) => said(`docker exec -u 0 praxel-${id}-app-1 sh -c "${line}" 2>&1`), state = async () => (await api('apps')).apps.find((a) => a.id === id)?.state, names = async (p) => (await calm(() => inside(p)))?.map((x) => x.name) || [];
    if (await state()) await job(await act('erase')); await gone(copies); const compose = 'services:\n  app:\n    image: alpine:3\n    init: true\n    command: ["sleep", "99999"]\n    volumes: ["./data:/data", "more:/more"]\nvolumes:\n  more:\n'; await works('an app with files in ./data runs', post('apps/custom', { name: 'E2E own', compose, env: '', port: 9005, url: '', icon: 'package', colors: ['#112233', '#445566'] }, 'PUT'));
    await run('echo first >/data/note; echo first >/more/note; chown -R 472 /data; chmod 700 /data'); await works('it is copied', act('backup')); const [file] = (await api(`apps/${id}`)).backups.map((x) => x.file);
    await works('the settings are copied although an app hides its files from PraxelOS', post('backups', { action: 'backup', kind: 'settings' })); const all = (await api('backups')).places.find((x) => x.place.startsWith('_settings')).copies[0], list = await said(`tar tzf ${all.path} | sed -n "s#^./apps/${id}/#:#p"`); ok('its Compose file is in there, its data is not', list.includes(':compose.yaml') && !list.includes(':data'), list); ok('the name of a copy says what it is and when', /^praxelos-\d{10}\.tar\.gz$/.test(all.file) && Math.abs(all.when - Date.now() / 1000) < 600, all);
    await run('echo second >/data/note; echo second >/more/note; touch /data/newer'); await works('it is restored', act('restore', file)); const back = await run('cat /data/note /more/note; stat -c owner=%u /data/note; ls /data'); ok('its folder and its storage are as they were, and belong to the same account', back.split('first').length === 3 && /owner=472/.test(back) && !/second|newer/.test(back), back); ok('it runs again', await state() === 'running', await state()); ok('nothing else is left in its folder', (await names(at)).sort().join() === '.env,app.json,compose.yaml,data', await names(at));
    await said(`cp ${all.path} ${copies}/${id}-1.tar.gz`); const no = await job(await act('restore', `${id}-1.tar.gz`)); ok('a copy of something else is refused', no.status === 'failed' && no.lines.some((l) => /not a whole copy of an app/.test(l)), no.lines); ok('and changes nothing', /first/.test(await run('cat /data/note')) && await state() === 'running', await state()); await post('backups', { action: 'delete', kind: 'settings', target: '', file: all.file });
    await works('it is erased', act('erase')); ok('with everything in its folder', !(await names(`${data}/apps`)).includes(id), await names(at)); await gone(copies);
    // A password PraxelOS made up when it installed an app is in the app's data as well, so an old copy brings it back.
    const kind = 'e2e-secret', shelf = `${data}/catalog`, send = (name, text) => raw(`files/upload?${new URLSearchParams({ path: `${shelf}/${kind}/${name}`, replace: '1' })}`, { method: 'POST', body: text }), put = (port) => post('apps', { id: kind, port, bind: '127.0.0.1', url: '', values: {} }), env = async () => (await api(`apps/${kind}`)).env, word = (t) => /^KEY='?(\w+)/m.exec(t)?.[1];
    if ((await api('apps')).apps.some((a) => a.id === kind)) await job(await post(`apps/${kind}`, { action: 'erase' })); await gone(`${data}/backups/${kind}`); await gone(`${shelf}/${kind}`); await post('files', { op: 'mkdir', to: shelf, name: kind });
    await send('app.json', JSON.stringify({ name: 'E2E secret', tagline: 'Made by the tests', category: 'Custom', icon: 'package', colors: ['#112233', '#445566'], port: 9006, fields: [{ key: 'KEY', label: 'Key', generate: true }] })); await send('compose.yaml', 'services:\n  app:\n    image: alpine:3\n    init: true\n    command: ["sleep", "99999"]\n    environment: { KEY: "${KEY}" }\n    ports: ["${BIND}:${PORT}:80"]\n');
    await works('an app that keeps nothing runs', put(9006)); const old = word(await env()); await works('it is copied', post(`apps/${kind}`, { action: 'backup' })); const copy = (await api(`apps/${kind}`)).backups[0].file; await works('it is erased', post(`apps/${kind}`, { action: 'erase' })); await works('and installed again at another port', put(9007)); const fresh = word(await env()); ok('with a password of its own', old?.length === 48 && fresh?.length === 48 && fresh !== old, [old, fresh]);
    await works('the old copy is restored', post(`apps/${kind}`, { action: 'restore', file: copy })); const now = await env(); ok('its password is back, and its new port stays', word(now) === old && /^PORT='?9007/m.test(now), now); ok('the app itself has it too', (await said(`docker exec praxel-${kind}-app-1 printenv KEY`)).includes(old)); ok('only PraxelOS may read it', (await inside(`${data}/apps/${kind}`)).find((x) => x.name === '.env')?.mode === '600', await inside(`${data}/apps/${kind}`));
    await works('it is erased', post(`apps/${kind}`, { action: 'erase' })); await gone(`${shelf}/${kind}`); await gone(`${data}/backups/${kind}`);
  },
  async steps() {
    const i = await api('info'), s = await api('steps'), own = await inside(i.data), file = own.find((x) => x.path === i.key), folder = (await inside(i.data.replace(/\/[^/]+$/, '') || '/')).find((x) => x.path === i.data);
    ok('First steps knows what is done and what is not', ['lock', 'copies', 'app'].every((k) => typeof s[k] === 'boolean'), s); ok('the key for stored passwords is there from the first day', file?.size === 64 && s.key === i.key, [i.key, s.key, file]);
    ok('only the account of PraxelOS may open it', file?.mode === '600' && file.owner === me && folder?.mode === '700' && folder.owner === me, [file, folder]); const as = `${me === 'root' ? 'runuser' : 'sudo -n'} -u tester --`, other = await said(`${as} cat ${i.key}`); ok('another person on this server cannot', /denied/i.test(other) && !/[0-9a-f]{64}/.test(other));
    ok('the setup code is gone once it was used', !own.some((x) => x.name === 'setup-code'), own.map((x) => x.name)); const ask = '/usr/local/bin/praxel-os setup-code', [mine, theirs] = [await said(ask), await said(`${as} ${ask}`)]; ok('asking for it says so', /already set up/.test(mine), mine); ok('and tells who may not ask to put sudo in front', /Put sudo in front/.test(theirs) && !/already set up/.test(theirs), theirs); ok('and the server knows where it listens', /:\d+$/.test(i.listen), i.listen);
    const unit = await said('systemctl show praxel-os -p OOMPolicy -p TimeoutStopUSec'); ok('one program that takes too much memory ends alone, and a copy may finish first', /OOMPolicy=continue/.test(unit) && /TimeoutStopUSec=1min 30s/.test(unit), unit);
  },
  async fleet() {
    await forget('pw');
    const login = { name: 'pw', user: 'tester', host: '127.0.0.1', port: 22, auth: 'password' };
    await fails('a wrong password is refused', 502, () => post('hosts', { ...login, secret: 'wrong', test: true })); ok('a failed test saves nothing', !(await api('hosts')).hosts.some((x) => x.name === 'pw'));
    const t = await post('hosts', { ...login, secret: 'only-for-tests', test: true }); ok('the test names the system', /Linux|Ubuntu/i.test(t.system), t);
    await post('hosts', { ...login, secret: 'only-for-tests' }); const all = await api('hosts'), h = all.hosts.find((x) => x.name === 'pw'); ok('the password never comes back', !JSON.stringify(all).includes('only-for-tests'));
    const p = `hosts/${h.id}/files`, d = `/home/tester/e2e-${Date.now()}`, n = "it's $(id) `x`;&.txt"; await post(p, { op: 'mkdir', to: '/home/tester', name: d.split('/').pop() });
    await post(p, { op: 'touch', to: d, name: n }); const names = async (at = d) => { const l = await api(`${p}?path=${encodeURIComponent(at)}`); return (l.items || l.entries).map((x) => x.name); }; ok('remote files keep odd names', (await names()).includes(n), await names());
    const f = `${d}/${n}`, q = `${p}/text?path=${encodeURIComponent(f)}`, was = await api(q); await post(`${p}/text`, { path: f, text: 'hello\n', stamp: was.stamp }, 'PUT'); ok('remote text is saved', (await api(q)).text === 'hello\n'); await fails('an older remote copy cannot overwrite', 409, () => post(`${p}/text`, { path: f, text: 'x', stamp: 'old' }, 'PUT'));
    const big = Buffer.alloc(5e6, 'praxel'), up = await raw(`${p}/upload?${new URLSearchParams({ path: `${d}/big.bin` })}`, { method: 'POST', body: big }); ok('upload to another server', up.ok, await up.text());
    const back = Buffer.from(await (await raw(`${p}/raw?path=${encodeURIComponent(`${d}/big.bin`)}`)).arrayBuffer()); ok('and download it unchanged', back.equals(big), String(back.length));
    const list = async () => { const l = await api(`${p}?path=${encodeURIComponent(d)}`); return l.items || l.entries; }, stop = await typed(`cd ${d}; ${BUSY}`, { host: h.id }); await grown(list); await post(p, { op: 'compress', paths: [`${d}/big.bin`, `${d}/busy.log`], name: 'pack' }); await stop(); ok('packs files there, also one that is written to', (await list()).find((x) => x.name === 'pack.tar.gz')?.size > 4e7, await list());
    await post(p, { op: 'chmod', paths: [`${d}/busy.log`], name: '000' }); await fails('what cannot be read there is not packed', 502, () => post(p, { op: 'compress', paths: [`${d}/busy.log`], name: 'half' })); ok('and no half archive stays there', !(await names()).includes('half.tar.gz'), await names());
    await post(p, { op: 'rename', paths: [`${d}/big.bin`], name: 'b.bin' }); await post(p, { op: 'delete', paths: [f] }); const l = await names(); ok('rename and delete', l.includes('b.bin') && !l.includes(n), l); await post(p, { op: 'delete', paths: [d] });
    const more = await api(`hosts/${h.id}/detail`); ok('lists its programs and services', more.processes.length > 0 && more.services.length > 0); 
    const { id } = await post('terminals', { host: h.id }); let out = ''; const w = new WebSocket(wire(id), { headers: { cookie: jar, origin: base } }); w.binaryType = 'arraybuffer'; w.onmessage = (e) => { out += typeof e.data === 'string' ? e.data : Buffer.from(e.data); }; await new Promise((r) => { w.onopen = r; }); w.send(Buffer.from('who""ami\n')); await until(() => /[\nl\r]tester\r/.test(out)); ok('terminal on it with the password', /[\nl\r]tester\r/.test(out), out); await api(`terminals/${id}`, { method: 'DELETE' });
    await api(`hosts/${h.id}`, { method: 'DELETE' });
  },
  async watch() {
    await forget('watched'); const h0 = { name: 'watched', user: 'tester', host: '127.0.0.1', port: 22, auth: 'password', secret: 'only-for-tests' }; await post('hosts', h0); const h = (await api('hosts')).hosts.find((x) => x.name === 'watched');
    let s; for (let i = 0; i < 40 && !s?.now; i++) { s = (await api('fleet')).find((x) => x.id === h.id)?.state; await wait(2000); } ok('watched with the others', s?.now?.mem > 0, s); await api(`hosts/${h.id}`, { method: 'DELETE' });
  },
  async kept() {
    const name = `e2e${Date.now() % 1e6}`, { id } = await post('terminals', { keep: name }), kept = async () => (await api('terminals/saved')).some((x) => x.name === name); for (let i = 0; i < 40 && !(await kept()); i++) await wait(500); await api(`terminals/${id}`, { method: 'DELETE' }); await wait(500);
    ok('a kept terminal outlives its window', await kept()); const again = await post('terminals', { keep: name }), mine = (await api('terminals')).find((t) => t.id === again.id); ok('a page that loads again knows which one it was', mine?.keep === name && mine.host === '', mine); let out = ''; const w = new WebSocket(wire(again.id), { headers: { cookie: jar, origin: base } }); w.onmessage = () => {}; await new Promise((r) => { w.onopen = r; }); await wait(800); w.send(Buffer.from('exit\n')); let there = true; for (let i = 0; there && i < 40; i++) { await wait(500); there = await kept(); } ok('and ends when told', !there, out);
  },
  async messages() {
    const got = []; const HELPER = await helper((q, r, body) => { if (q.url === '/hook') got.push({ body, auth: q.headers.authorization }); r.statusCode = q.url === '/hook' ? 200 : 500; r.end('ok'); });
    await fails('a service that fails is not saved', 502, () => post('messages', { kind: 'webhook', to: `${HELPER}/broken`, secret: '' })).catch(() => {}); ok('none saved', !(await api('messages')).channels.some((c) => c.to.includes('/broken')));
    await post('messages', { kind: 'webhook', to: `${HELPER}/hook`, secret: 'a-token' }); ok('the test message arrives with its key', /connected/.test(got[0]?.body) && got[0].auth === 'Bearer a-token', got); const c = (await api('messages')).channels.find((x) => x.to.endsWith('/hook'));
    await api(`messages/${c.id}`, { method: 'DELETE' }); const m = await api('messages'); await post('messages', { cpu: 90, mem: 90, disk: 80 }, 'PUT'); ok('limits are kept', (await api('messages')).limits.disk === 80); await post('messages', m.limits, 'PUT');
  },
  async backups() {
    let b = await api('backups'); ok('finds the database', b.databases.some((d) => d.name === 'e2e-db' && d.engine === 'postgres'), b.databases);
    await works('database backup', post('backups', { action: 'backup', kind: 'database', target: 'e2e-db' })); b = await api('backups'); const c = b.places.find((x) => x.place.includes('e2e-db'))?.copies[0]; ok('it is listed', c?.size > 100, b.places);
    await works('database restore', post('backups', { action: 'restore', kind: 'database', target: 'e2e-db', file: c.file })); await works('settings backup', post('backups', { action: 'backup', kind: 'settings' }));
    await works('folder backup', post('backups', { action: 'backup', kind: 'folder', target: `${home}/demo` })); await fails('a path trick is refused', 400, () => post('backups', { action: 'delete', kind: 'database', target: 'e2e-db', file: '../../auth.json' }));
    // A log that grows while it is copied is no reason to call a backup failed.
    const d = `${home}/e2e-busy`, list = async () => { const l = await api(`files?path=${d}`); return l.items || l.entries; }; await post('files', { op: 'mkdir', to: home, name: 'e2e-busy' }).catch(() => {}); const stop = await typed(BUSY, { cwd: d }); await grown(list); const j = await works('a folder with a log that grows meanwhile is backed up', post('backups', { action: 'backup', kind: 'folder', target: d })); ok('and it did grow', /changed as we read/.test(j.lines.join('\n')), j.lines.join('\n'));
    await post('files', { op: 'compress', paths: [`${d}/busy.log`], name: 'busy' }); ok('Files packs such a log too', (await list()).find((x) => x.name === 'busy.tar.gz')?.size > 4e7, await list()); await stop(); const old = await post('files', { op: 'trash', paths: [d] }); await post('files', { op: 'erase', paths: old.undo || old.ids }); for (const x of (await api('backups')).places.find((x) => x.place.includes('e2e-busy')).copies) await post('backups', { action: 'delete', kind: 'folder', target: d, file: x.file });
    await post('backups', { kind: 'settings', target: '', day: null, hour: 3, keep: 2 }, 'PUT'); const p = (await api('backups')).plans.find((x) => x.kind === 'settings'); ok('a schedule is saved', p?.keep === 2); const nightly = async () => (await api('steps')).copies; ok('First steps ticks off the nightly copies', await nightly()); await api(`backups/${p.id}`, { method: 'DELETE' }); const more = (await api('backups')).plans.length; ok('and has them to do again without one', (await nightly()) === more > 0, more);
    await post('backups', { action: 'delete', kind: 'database', target: 'e2e-db', file: c.file }); ok('a copy can be deleted', !(await api('backups')).places.some((x) => x.copies.some((y) => y.file === c.file)));
  },
  async people() {
    const made = (n, name) => `ssh-ed25519 ${Buffer.concat([Buffer.from([0, 0, 0, 11]), Buffer.from('ssh-ed25519'), Buffer.from([0, 0, 0, 32]), Buffer.alloc(32, n)]).toString('base64')} ${name}`, key = made(7, 'e2e@test'), has = async (n) => (await api('users')).find((u) => u.name === n);
    if (await has('e2euser')) await post('users', { name: 'e2euser', action: 'remove' }); await post('users', { action: 'add', name: 'e2euser', key }); ok('adds a person', await has('e2euser')); await post('users', { name: 'e2euser', action: 'admin' }); ok('sudo on', (await has('e2euser')).admin); await post('users', { name: 'e2euser', action: 'not-admin' }); ok('sudo off', !(await has('e2euser')).admin);
    await post('users', { name: 'e2euser', action: 'block' }); ok('blocks', (await has('e2euser')).blocked); await post('users', { name: 'e2euser', action: 'remove' }); ok('removes', !await has('e2euser')); await fails('root is off limits', 409, () => post('users', { name: 'root', action: 'remove' })); await fails('no removing yourself', 409, () => post('users', { name: me, action: 'remove' }));
    await post('keys', { add: made(8, 'stays@test') }).catch((e) => { if (e.status !== 409) throw e; }); /* the last key cannot be removed */ const left = (await api('keys')).keys.find((x) => x.name === 'e2e@test'); if (left) await post('keys', { remove: left.print }); /* from a run that was cut off */ await post('keys', { add: key }); const k = (await api('keys')).keys.find((x) => x.name === 'e2e@test'); ok('allows a key', !!k); await post('keys', { remove: k.print }); ok('takes it away', !(await api('keys')).keys.some((x) => x.print === k.print)); await fails('a private key is refused', 400, () => post('keys', { add: '-----BEGIN OPENSSH PRIVATE KEY-----' }));
    // The name of a key in an old character set: the file must come out byte by byte as it went in.
    const kf = `${home}/.ssh/authorized_keys`, bytes = async () => Buffer.from(await (await raw(`files/raw?path=${kf}`)).arrayBuffer()), before = Buffer.concat([await bytes(), Buffer.from(made(9, 'jos')), Buffer.from([0xe9, 10])]), put = async (body) => (await raw(`files/upload?${new URLSearchParams({ path: kf, replace: '1' })}`, { method: 'POST', body })).ok, first = await bytes();
    await put(before); await post('keys', { add: key }); const during = await bytes(); await post('keys', { remove: k.print }); ok('and every other key stays exactly as it was', during.length > before.length && during.subarray(0, before.length).equals(before) && before.equals(await bytes())); await put(first); await post('files', { op: 'chmod', paths: [kf], name: '600' });
  },
  /** People of this PraxelOS: what each may do, what is theirs alone, and how they come and go. */
  async family() {
    const first = 'a-first-test-password', own = 'their-own-test-password', name = 'Test Guest', all = async () => (await api('people')).people, change = (id, v) => post(`people/${id}`, v);
    const enter = (who, password) => raw('auth/login', { method: 'POST', json: { who, password }, headers: { cookie: '' } }), door = async () => (await (await fetch(`${base}/api/public`)).json()).several;
    const device = async (who, password) => { const r = await enter(who, password), t = await r.text(); if (!r.ok) throw Object.assign(new Error(t), { status: r.status }); return { cookie: (r.headers.get('set-cookie') || '').split(';')[0], 'x-praxel': JSON.parse(t).key }; };
    /** The same questions, asked by somebody else. */
    const by = (h) => (p, o = {}) => api(p, { ...o, headers: { ...h, ...o.headers } });
    for (const p of await all()) if (/^test /i.test(p.name)) await api(`people/${p.id}`, { method: 'DELETE' }); // from a run that was cut off
    const erase = async () => { if ((await api('apps')).apps.find((a) => a.id === 'family-app')?.state) await job(await post('apps/family-app', { action: 'erase' })); }; await erase();
    await works('an app for everybody', post('apps/custom', { name: 'Family app', compose: 'services:\n  app:\n    image: alpine:3\n    init: true\n    command: ["sleep", "99999"]\n', env: 'SECRET=not-for-guests', port: 9013, url: '', icon: 'package', colors: ['#112233', '#445566'] }, 'PUT'));
    const boss = await api('me'); ok('the owner is alone at first', boss.role === 'owner' && boss.id === 'owner' && !(await door()), boss);
    await fails('a short first password is refused', 400, () => post('people', { name, role: 'guest', password: 'short' })); await fails('nobody becomes a second owner', 400, () => post('people', { name, role: 'owner', password: first }));
    const p = await post('people', { name, role: 'guest', apps: ['family-app'], password: first, face: 'drawn:nobody' }); ok('a person is added', /^[0-9a-f]{12}$/.test(p.id) && p.fresh && p.role === 'guest' && p.devices === 0, p); ok('from then on the sign-in page asks for a name', await door());
    await fails('a name is taken only once', 409, () => post('people', { name: 'TEST  guest', role: 'guest', password: first }));
    const h = await device('test GUEST', first), sam = by(h), who = await sam('me'); ok('they sign in with their name', who.id === p.id && who.fresh && who.role === 'guest', who);
    await fails('and first choose a password of their own', 403, () => sam('apps')); await sam('auth/password', { method: 'POST', json: { current: first, password: own } }); ok('then the desktop opens', !(await sam('me')).fresh); await fails('the first password no longer works', 401, () => enter(name, first));
    const list = (await sam('apps')).apps; ok('they see the apps chosen for them', list.map((a) => a.id).join() === 'family-app' && list[0].name === 'Family app', list); ok('and nothing of what is behind those', !/not-for-guests|compose|alpine/.test(JSON.stringify(list)), list); await fails('files are not for guests', 403, () => sam('files?path=/'));
    await inTurn(async () => {
      const mine = await api('prefs'), theirs = await sam('prefs'); ok('their desktop starts with the look of this server and nothing personal', (theirs.os || '') === (mine.os || '') && !theirs.notes && !theirs.links?.length && !theirs.widgets, theirs);
      await sam('prefs', { method: 'PUT', json: { ...theirs, name: 'Their place', theme: 'slate' } }); const now = await api('prefs'); ok('their settings are their own', (await sam('prefs')).name === 'Their place' && now.name === mine.name && now.rev === mine.rev, [mine.rev, now.rev]);
    });
    const dot = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64'), give = (to) => sam(to, { method: 'POST', body: dot, headers: { 'content-type': 'image/png' } });
    const f = await give('me/picture'); ok('they have a picture of their own', f.face.startsWith('own:') && Buffer.from(await (await raw(`people/${p.id}/picture`)).arrayBuffer()).equals(dot), f); await fails('words are no picture', 400, () => sam('me/picture', { method: 'POST', body: '<svg/>', headers: { 'content-type': 'image/png' } }));
    const w = await give('pictures'); ok('their wallpapers stay with them', (await sam('pictures')).some((x) => x.id === w.id) && !(await api('pictures')).some((x) => x.id === w.id)); await fails('nobody else opens those', 404, () => raw(`pictures/${w.id}`)); ok('and they see only their own devices', (await sam('auth')).sessions.length === 1, await sam('auth'));
    // What somebody may do changes at once, also on a page that is open.
    const rev = (await sam('metrics')).me; await change(p.id, { role: 'admin' }); ok('a new role counts at once, and their page hears of it', (await sam('metrics')).me !== rev && (await sam('files?path=/')).entries.length > 0);
    await fails('an administrator cannot make another', 403, () => sam('people', { method: 'POST', json: { name: 'Test Other', role: 'admin', password: first } })); await fails('nor change the owner', 403, () => sam('people/owner', { method: 'POST', json: { password: first } })); await fails('nor remove themselves', 403, () => sam(`people/${p.id}`, { method: 'DELETE' }));
    const kid = await sam('people', { method: 'POST', json: { name: 'Test Kid', role: 'guest', password: first } }); await sam(`people/${kid.id}`, { method: 'DELETE' }); ok('but they look after guests', !(await all()).some((x) => x.id === kid.id)); ok('the log says who it was', (await api('activity')).some((a) => a.action === 'person-remove' && a.who === name), (await api('activity')).slice(0, 4));
    const t = await sam('terminals', { method: 'POST', json: { cwd: '/tmp' } }), ws = new WebSocket(`${base.replace('http', 'ws')}/api/terminals/${t.id}/ws?k=${h['x-praxel']}`, { headers: { cookie: h.cookie, origin: base } }); let shut = false; ws.onclose = () => { shut = true; }; await new Promise((r, no) => { ws.onopen = r; ws.onerror = () => no(new Error('no terminal')); });
    await change(p.id, { role: 'guest', apps: [] }); await until(() => shut); ok('an open terminal closes when the right to it is gone', shut); await fails('and files with it', 403, () => sam('files?path=/')); ok('without apps they see none', !(await sam('apps')).apps.length);
    await change(p.id, { blocked: true }); await fails('someone who is locked out is out at once', 401, () => sam('me')); await fails('and cannot come back', 403, () => enter(name, own)); await change(p.id, { blocked: false }); const again = by(await device(name, own)); ok('until somebody lets them in again', (await again('me')).id === p.id);
    await change(p.id, { password: first }); await fails('a new first password signs their devices out', 401, () => again('me')); ok('and has to be changed again', (await by(await device(name, first))('me')).fresh);
    await fails('nobody removes the owner', 403, () => api('people/owner', { method: 'DELETE' })); await api(`people/${p.id}`, { method: 'DELETE' }); await fails('whoever was removed cannot sign in', 401, () => enter(name, first)); const left = await said(`ls -A ${(await api('info')).data}/people; echo end`); ok('and nothing of theirs is left', /end/.test(left) && !left.includes(p.id), left); ok('the owner is alone again', !(await door())); await erase();
  },
  /** The name of the machine, its clock, and a restart for later. */
  async machine() {
    const was = await api('machine'), set = (v) => post('machine', v); ok('knows its name, its time and where that is', !!was.hostname && !!was.zone && Math.abs(was.now - Date.now() / 1000) < 120 && was.can.name && was.can.zone && was.planned === null, was);
    const z = await set({ zone: 'Asia/Kolkata' }); ok('the time zone changes', z.zone === 'Asia/Kolkata' && /\+0530/.test(await said('date +%z')), z); for (const x of ['', 'Nowhere/Town', '../../../etc/passwd', '/etc/localtime', 'UTC;id']) await fails(`${x || 'nothing'} is no time zone`, 400, () => set({ zone: x })); await set({ zone: was.zone }); ok('and back', (await api('machine')).zone === was.zone);
    const n = await set({ hostname: 'Test-Name' }); ok('the machine gets another name', n.hostname === 'test-name' && /name=test-name/.test(await said('echo name=$(uname -n)')), n); const host = await said('getent hosts test-name'), root = await said('sudo -n true'); ok('it finds itself under it', /^\s*[\da-f.:]+\s+test-name/m.test(host) && !/unable to resolve/.test(root), host + root); ok('About shows it too', (await api('info')).hostname === 'test-name');
    for (const x of ['', '-a', 'a b', 'a.b', '$(id)', 'x'.repeat(64)]) await fails(`"${x.slice(0, 9)}" is no name`, 400, () => set({ hostname: x })); await set({ hostname: was.hostname });
    const p = await post('power', { action: 'reboot', in: 90 }), at = p.planned?.at; ok('a restart for later is planned', p.planned?.action === 'reboot' && Math.abs(at - Date.now() / 1000 - 5400) < 90, p); ok('every page sees it', Math.abs((await api('machine')).planned?.at - at) < 2); ok('another plan takes its place', (await post('power', { action: 'shutdown', in: 600 })).planned?.action === 'shutdown');
    await post('power', { action: 'cancel' }); ok('and it can be called off', (await api('machine')).planned === null); await fails('not later than in a week', 400, () => post('power', { action: 'reboot', in: 20000 })); ok('nothing is planned then', (await api('machine')).planned === null);
  },
  async domains() {
    await fails('a wrong Cloudflare token is refused', 400, () => post('domains', { token: 'not-a-real-token' })); const c = await post('certs', { host: 'example.com' }); ok('reads a certificate', c.trusted && c.until * 1000 > Date.now() && c.issuer, c); await api('certs?host=example.com', { method: 'DELETE' });
    await fails('host names cannot be flags', 400, () => post('certs', { host: '-connect' }));
  },
  async passkeys() {
    const { generateKeyPairSync, sign, createHash, randomBytes } = await import('node:crypto'), b = (x) => Buffer.from(x).toString('base64url'), host = new URL(base).hostname;
    const { publicKey, privateKey } = generateKeyPairSync('ec', { namedCurve: 'P-256' }), id = b(randomBytes(20)), data = (n, flags = 5) => { const c = Buffer.alloc(4); c.writeUInt32BE(n); return Buffer.concat([createHash('sha256').update(host).digest(), Buffer.from([flags]), c]); }, client = (type, challenge, origin = base) => Buffer.from(JSON.stringify({ type, challenge, origin }));
    await fails('adding needs the password', 403, () => post('passkeys', { current: 'nope' })); let o = await post('passkeys', { current: pw }); const add = (over = {}) => post('passkeys', { id, name: 'e2e', client: b(client('webauthn.create', o.challenge)), data: b(data(0)), key: b(publicKey.export({ type: 'spki', format: 'der' })), ...over }, 'PUT');
    await fails('another site is refused', 400, () => add({ client: b(client('webauthn.create', o.challenge, 'https://evil.example')) })); o = await post('passkeys', { current: pw }); await add(); ok('a passkey is added', (await api('passkeys')).some((k) => k.id === id)); ok('First steps does not take it for a second lock', !(await api('steps')).lock);
    const enter = async (n, over = {}, flags) => { const q = await (await raw('auth/passkey', { method: 'POST', headers: { cookie: '' } })).json(), c = client('webauthn.get', over.challenge || q.challenge), d = data(n, flags); return raw('auth/passkey/login', { method: 'POST', headers: { cookie: '' }, json: { id: over.id || id, client: b(c), data: b(d), signature: b(sign('sha256', Buffer.concat([d, createHash('sha256').update(c).digest()]), privateKey)) } }); };
    const r = await enter(1); ok('signs in with it', r.ok && !!r.headers.get('set-cookie'), await r.text()); ok('a copied key is refused', (await enter(1)).status === 401); ok('without a fingerprint it is refused', (await enter(5, {}, 1)).status === 401); ok('an old request is refused', (await enter(6, { challenge: o.challenge })).status === 401); ok('an unknown key gets 404', (await enter(7, { id: b('other') })).status === 404);
    await api(`passkeys/${id}`, { method: 'DELETE' }); ok('and it can be removed', !(await api('passkeys')).some((k) => k.id === id));
  },
  async ai() {
    const seen = []; const HELPER = await helper((q, r, body) => {
      if (q.url === '/v1/models') return r.end(JSON.stringify({ data: [{ id: 'tiny' }] })); seen.push({ body: JSON.parse(body), auth: q.headers.authorization }); r.setHeader('content-type', 'text/event-stream');
      for (const t of ['Hel', 'lo ', 'नमस्ते']) r.write(`data: ${JSON.stringify({ choices: [{ delta: { content: t } }] })}\n\n`); r.end(`data: ${JSON.stringify({ choices: [], usage: { prompt_tokens: 1000, completion_tokens: 500 } })}\n\ndata: [DONE]\n\n`); });
    const p = await post('ai', { id: '', name: 'e2e', base: `${HELPER}/v1`, key: 'sk-e2e-secret', model: '', price_in: 2, price_out: 4 }), all = JSON.stringify(await api('ai')); ok('the AI key never comes back', !all.includes('sk-e2e-secret')); ok('lists models', (await api(`ai/providers/${p.id}`)).includes('tiny'));
    const ask = async (o) => (await (await raw('ai/ask', { method: 'POST', json: { chat: '', provider: p.id, model: 'tiny', text: 'hi', ...o } })).text()).trim().split('\n').map((l) => JSON.parse(l)), before = (await api('spend')).total, a = await ask({}); ok('streams an answer', a.map((x) => x.t || '').join('') === 'Hello नमस्ते', a); const done = a.at(-1).done; ok('counts tokens and cost', done?.in === 1000 && Math.abs(done.cost - 0.004) < 1e-9, a.at(-1)); ok('sends the key', seen[0].auth === 'Bearer sk-e2e-secret');
    const chat = a.find((x) => x.chat).chat; await ask({ chat, text: 'again' }); ok('remembers the talk', seen[1].body.messages.length >= 3, seen[1]?.body); ok('adds up', Math.abs((await api('spend')).total - before - 0.008) < 1e-6);
    await Promise.all([ask({ chat, text: 'from the phone' }), ask({ chat, text: 'from the desk' })]); const talk = (await api(`ai/chats/${chat}`)).messages; ok('two messages at the same moment both stay', talk.length === 8 && ['from the phone', 'from the desk'].every((t) => talk.some((m, i) => m.content === t && talk[i + 1]?.role === 'assistant')), talk);
    await post('ai', { budget: 0.001 }, 'PUT'); const no = await raw('ai/ask', { method: 'POST', json: { chat: '', provider: p.id, model: 'tiny', text: 'hi' } }); ok('stops at the limit', !no.ok || /limit/i.test(await no.text()), String(no.status)); await post('ai', { budget: 0 }, 'PUT'); await api(`ai/chats/${chat}`, { method: 'DELETE' }); await api(`ai/providers/${p.id}`, { method: 'DELETE' });
  },
  async projects() {
    for (const p of await api('projects')) if (p.name === 'e2e') await job(await post(`projects/${p.id}`, { action: 'remove' }));
    const p = await post('projects', { name: 'e2e', repo: `ssh://${me}@127.0.0.1${home}/demo.git`, branch: 'main', inner: 80, live_port: 8110, staging_port: 8111, env: 'COLOUR=blue\n' }), get = async () => (await api('projects')).find((x) => x.id === p.id), at = `projects/${p.id}`;
    await works('builds for staging', post(at, { action: 'staging' })); let s = await get(); for (let i = 0; i < 5 && s.staging_state !== 'running'; i++) { await wait(1500); s = await get(); } /* Docker is slow to answer while the other groups run */ ok('staging runs, live does not', s.staging_state === 'running' && !s.live, s); await works('releases it', post(at, { action: 'release' })); s = await get(); const first = s.live; ok('live runs', s.live_state === 'running');
    const again = await post(at, { action: 'release' }); await wait(500); await api(`jobs/${again.job}`, { method: 'DELETE' }); await job(again); s = await get(); ok('a release that is cancelled halfway still ends with a version that runs', s.live_state === 'running' && s.live === first, s); const plain = (await inside(`${(await api('info')).data}/deploy`)).map((x) => x.name).filter((x) => x.endsWith('.env')); ok('and leaves no settings in plain text behind', !plain.length, plain);
    ok('it serves the page', /version-one/.test(await said('curl -s localhost:8110'))); await said('cd ~/demo && sed -i "s/^RUN.*/CMD exit 1/" Dockerfile && git commit -qam broken && git push -q ~/demo.git main'); const j = await job(await post(at, { action: 'staging' })); ok('a broken version is refused', j.status === 'failed', j.lines.slice(-4)); ok('the good one is still live', /version-one/.test(await said('curl -s localhost:8110')) && (await get()).live === first);
    await works('removes the project', post(at, { action: 'remove' })); await said('cd ~/demo && git revert -n HEAD && git commit -qm fixed && git push -q ~/demo.git main');
  },
  async addons() {
    await fails('an add-on cannot get your home folder', 400, () => post('plugins', { id: 'music', folder: '~' })); await post('plugins', { id: 'music', folder: '~/Music' }); const { src } = await api('plugins/music', { method: 'POST' }), at = src.replace('index.html', ''), g = (p, o) => fetch(`${base}${at}${p}`, o); ok('an add-on goes on with its address after a lock', (await post('plugins/music', { was: src })).src === src);
    const page = await fetch(base + src); ok('it gets the paging helper', (await fetch(base + src.replace(/[^/]*$/, 'pages.js'))).ok); ok('it opens without your session, locked in', page.ok && /^sandbox /.test(page.headers.get('content-security-policy')) && !page.headers.get('content-security-policy').includes('allow-same-origin')); ok('a wrong token opens nothing', (await fetch(`${base}/p/${'0'.repeat(48)}/index.html`)).status === 403);
    const w = await raw(`files/upload?${new URLSearchParams({ path: `${home}/Music/e2e.mp3`, replace: '1' })}`, { method: 'POST', body: 'ID3' }); await w.text(); ok('lists its folder', (await (await g('~/files')).json()).files.some((f) => f.path === 'e2e.mp3')); ok('and nothing outside it', [403, 404].includes((await g('~/raw?path=../.ssh/authorized_keys')).status)); ok('no messages without asking', (await g('~/notify', { method: 'POST', body: 'x' })).status === 403);
    await g('~/data', { method: 'POST', body: '{"a":1}' }); ok('keeps its data', (await (await g('~/data')).json()).a === 1); await post('plugins', { id: 'music', folder: '~/Music' }); ok('also when it is installed again', (await (await g('~/data')).json())?.a === 1); const kit = await (await g('sdk.css')).text(), faces = [...new Set([...kit.matchAll(/url\((fonts\/[^)]+)\)/g)].map((m) => m[1]))], got = await Promise.all(faces.map(async (f) => { const r = await g(f); return r.ok && (await r.arrayBuffer()).byteLength > 5000; })); ok('it gets the typefaces of every look', faces.length > 12 && got.every(Boolean) && kit.includes('OS Segoe'), faces.length); await api('plugins/music', { method: 'DELETE' }); ok('its door closes when removed', (await g('index.html')).status === 403);
  },
  async panels() {
    const { token } = await post('devices', { name: 'e2e' }), with_ = (p, o = {}) => fetch(`${base}/api/${p}`, { ...o, headers: { authorization: `Bearer ${token}`, 'x-praxel': '1' } }), w = await with_('widget'); ok('a device reads the numbers', w.ok && (await w.json()).metrics.mem.total > 0); ok('and nothing else', (await with_('info')).status === 401 && (await with_('widget', { method: 'POST' })).status >= 401 && (await with_('files?path=/')).status === 401);
    const d = (await api('devices')).find((x) => x.name === 'e2e'); await api(`devices/${d.id}`, { method: 'DELETE' }); ok('a removed device is locked out', (await with_('widget')).status === 401);
    // Two changes at once must not undo each other.
    const mine = async () => (await api('devices')).filter((x) => /^e2e-\d$/.test(x.name)), away = async () => Promise.all((await mine()).map((x) => api(`devices/${x.id}`, { method: 'DELETE' }))); await away(); await Promise.all([...Array(9).keys()].map((i) => post('devices', { name: `e2e-${i}` }))); ok('nine changes at the same moment all count', (await mine()).length === 9, (await mine()).map((x) => x.name)); await away(); ok('also when they take something away', !(await mine()).length, (await mine()).map((x) => x.name)); await away(); ok('finds a town', (await api('weather?q=Lisbon')).results?.length > 0);
  },
};
await Promise.all(Object.entries(G).filter(([k]) => !only.length || only.includes(k)).map(async ([k, f]) => { try { await f(); } catch (e) { ok(`${k} finished`, false, e.stack); } }));
if (!only.length) await mistakes(); console.log(`\n${good} passed, ${bad} failed`); setTimeout(() => process.exit(bad ? 1 : 0), 500);
