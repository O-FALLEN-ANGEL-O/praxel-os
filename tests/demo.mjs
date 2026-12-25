// PraxelOS with made-up data, for trying the interface without a server.
//
//   node tests/demo.mjs [port]     then open http://localhost:7800
//
// DEMO_LOGIN=1 starts signed out: any password of 12 or more characters works, one that starts with "wrong" does not.
// Arun also needs a code: any six digits except 000000.
// DEMO_LOGIN=setup shows the first run. The setup code is demo.
// DEMO_WHO=admin or guest signs in as one of the other people. DEMO_WHO=fresh is one who has to choose a password first.
// A restart takes DEMO_AWAY seconds (9), and shutting down takes this copy off for a minute. The command from
// Settings, About that updates PraxelOS takes two seconds, and then it is another build.
// DEMO_EMPTY=1 is a brand-new server with nothing installed.
// DEMO_PREFS=file keeps your settings in that file. Everything else is forgotten when this stops.
// PRAXEL_ART=program draws the wallpapers (build it from art/). Without it they are one plain colour.
// PRAXEL_ICONS=program reads icon packs (build it from icons/). Without it none can be added.
import { createHash, randomBytes } from 'node:crypto';
import { execFile } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join, posix, resolve } from 'node:path';

const ROOT = resolve(import.meta.dirname, '..'), { env } = process, PORT = +process.argv[2] || 7800, EMPTY = env.DEMO_EMPTY === '1';
const MIN = 60, HOUR = 3600, DAY = 86400, MB = 2 ** 20, GB = 2 ** 30, now = () => Math.floor(Date.now() / 1000), START = now();
const read = (p) => readFileSync(join(ROOT, p), 'utf8');
const hex = (n, from = randomBytes(20)) => createHash('sha256').update(from).digest('hex').slice(0, n);
const fail = (status, text) => { throw Object.assign(new Error(text), { status }); };
const clamp = (v, a, b) => Math.min(b, Math.max(a, v)), tenth = (v) => Math.round(v * 10) / 10;
/** Rows on lines of their own or split by //, cells split by a bar. */
const table = (t) => t.trim().split(/\n| \/\/ /).map((l) => l.split('|').map((c) => c.trim()));
/** What a server in use has, and what a new one has instead. */
const used = (v, bare = []) => (EMPTY ? bare : v);
/** "3h" is the moment three hours before this program started. */
const back = (s) => START - Math.round(parseFloat(s) * { m: MIN, h: HOUR, d: DAY }[s.at(-1)]);
/** The same number from 0 to 1 for the same input, so nothing jumps between two requests. */
const roll = (i, salt = 0) => { let x = Math.imul(i ^ Math.imul(salt + 1, 0x9E3779B1), 0x85EBCA6B); x = Math.imul(x ^ (x >>> 13), 0xC2B2AE35); return ((x ^ (x >>> 16)) >>> 0) / 2 ** 32; };
const seed = (s) => parseInt(hex(7, s), 16);
/** A smooth wobble from 0 to 1. It depends on the time only, so history and live numbers agree. */
const drift = (t, every, salt) => { const x = t / every, i = Math.floor(x), f = x - i, s = f * f * (3 - 2 * f); return roll(i, salt) * (1 - s) + roll(i + 1, salt) * s; };

// ================================================================ The data

// ---- The machine ----
const NAME = 'lighthouse', HOME = '/home/ubuntu', DATA = '/var/lib/praxel-os', MEM = 12.5e9; let BOOT = back(used('23.3d', '41m'));
const KEY = `${DATA}/secret.key`;
const INFO = { listen: '127.0.0.1:7700', key: KEY, hostname: NAME, os: 'Ubuntu 24.04.3 LTS', kernel: '6.14.0-1018-oracle', arch: 'aarch64', cpu: null, cores: 2, ips: used(['10.0.0.118', '100.82.14.7'], ['10.0.0.118']), docker: '28.5.2', user: 'ubuntu', root: false, systemd: true,
  oracle: { name: NAME, shape: 'VM.Standard.A1.Flex', region: 'eu-frankfurt-1', ocpus: 2, memory_gb: 12 }, version: /^version = "(.+)"/m.exec(read('Cargo.toml'))[1], data: DATA,
  installer: 'https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh' };
// How much a home asks of its server, hour by hour: breakfast, lunch, and films in the evening.
const RHYTHM = [.36, .2, .1, .06, .05, .09, .22, .43, .5, .44, .38, .4, .5, .47, .4, .41, .47, .58, .7, .86, .97, 1, .84, .6];
function load(t, fine = 1) {
  const d = new Date(t * 1000), h = d.getHours() + d.getMinutes() / 60 + d.getSeconds() / HOUR, at = Math.floor(h), w = (every, salt) => drift(t, every, salt);
  const day = used(RHYTHM[at] + (RHYTHM[(at + 1) % 24] - RHYTHM[at]) * (h - at), .04), copies = used(Math.max(0, 1 - Math.abs(h - 3.3) / .5), 0); // backups run after three at night
  return { t, cpu: tenth(clamp(1.5 + day * 14 + w(900, 1) * (2 + day * 13) + w(400, 2) ** 9 * 44 + copies * 36 + fine * w(7, 3) * 4, .3, 100)), mem: tenth(used(46, 7) + day * 7 + w(7200, 4) * 4 + copies * 3 + w(200, 5) * .7),
    rx: Math.round(9e3 + day * 3e5 * w(600, 6) + w(300, 7) ** 9 * 7e6 + fine * w(5, 8) * 2e4), tx: Math.round(12e3 + day * day * 1.7e6 * w(1500, 9) + w(240, 10) ** 8 * 3e6 + copies * 2.1e6 + fine * w(4, 11) * 3e4),
    read: Math.round(day * 5e5 * w(800, 12) + copies * 4.4e7 + w(350, 13) ** 10 * 2e7), write: Math.round(5e4 + day * 3e5 * w(700, 14) + copies * 2.3e7 + w(260, 15) ** 9 * 9e6) };
}
function metrics() {
  const n = load(now()), disks = used([['/', '/dev/sda1', 96.7, .613], ['/srv/media', '/dev/sdb', 147, .872]], [['/', '/dev/sda1', 96.7, .041]]).map(([mount, device, size, part]) => ({ mount, device, kind: 'ext4', used: Math.round(size * part * GB), free: Math.round(size * (1 - part) * GB), total: Math.round(size * GB), pct: tenth(part * 100) }));
  return { now: n, cores: [21, 22].map((s) => tenth(clamp(n.cpu * (.6 + .8 * drift(n.t, 9, s)), 0, 100))), load: [30, 240, 700].map((ago) => Math.round(load(n.t - ago, 0).cpu * 2.4) / 100), uptime: n.t - BOOT,
    mem: { total: MEM, used: Math.round(MEM * n.mem / 100), cached: Math.round(MEM * used(.33, .11)), swap_total: 2 * GB, swap_used: used(214 * MB, 0) }, disks, temp: null, rev, version: INFO.version, build };
}
function history(span) {
  const [n, every] = span === 'day' ? [1440, 60] : [150, 2], t = now() - now() % every, have = Math.min(n, Math.floor((t - BOOT) / every));
  return Array.from({ length: have }, (_, i) => load(t - (have - 1 - i) * every, span === 'day' ? 0 : 1));
}

// ---- Apps from the real catalog, and their containers ----
const YAML = {}, STORE = readdirSync(join(ROOT, 'catalog')).map((id) => {
  const m = JSON.parse(read(`catalog/${id}/app.json`)); YAML[id] = read(`catalog/${id}/compose.yaml`);
  return { arch: ['x86_64', 'aarch64'], ram_mb: 0, site: '', notes: '', ...m, id, fields: (m.fields || []).map((f) => ({ kind: '', default: '', help: '', generate: false, required: false, ...f })) };
}).sort((a, b) => a.name.localeCompare(b.name));
/** The parts of a Compose file: name, picture and the port inside. */
function parts(yaml) {
  const out = []; let on = false;
  for (const l of yaml.split('\n')) {
    const name = /^ {2}([\w.-]+):\s*$/.exec(l), image = /^\s+image: *"?([^"\s]+)/.exec(l), port = /\$\{PORT\}:(\d+)/.exec(l);
    if (/^\S/.test(l)) on = l.startsWith('services:'); else if (on && name) out.push({ name: name[1], image: 'local' }); else if (on && out.length) { if (image) out.at(-1).image = image[1]; if (port) out.at(-1).port = port[1]; }
  }
  return out;
}
const apps = new Map(), boxes = [], ofApp = (id) => boxes.filter((b) => b.project === `praxel-${id}`);
const state = (id) => { const b = ofApp(id), up = b.filter((x) => x.state === 'running').length; return !b.length ? 'missing' : up === b.length ? 'running' : up ? 'partial' : 'stopped'; };
function add(m, { values = {}, url = '', port = m.port, bind = '127.0.0.1', compose = YAML[m.id], custom = false, installed = now(), extra = '' } = {}) {
  const all = { APP_URL: url || `http://localhost:${port}`, BIND: bind, PORT: port, TZ: 'Europe/Berlin', ...Object.fromEntries(m.fields.map((f) => [f.key, values[f.key] || (f.generate ? hex(48) : f.default)])) };
  apps.set(m.id, { manifest: m, port, bind, url, installed, custom, kept: false, compose, env: `${Object.keys(all).sort().map((k) => `${k}='${all[k]}'`).join('\n')}\n${extra}` });
}
const clear = (id) => ofApp(id).forEach((b) => boxes.splice(boxes.indexOf(b), 1));
const bring = (id, since = now()) => { const a = apps.get(id); clear(id); boxes.push(...parts(a.compose).map((p) => ({ id: hex(12), name: `praxel-${id}-${p.name}-1`, image: p.image, project: `praxel-${id}`, state: 'running', since, port: p.port && a.port, ports: p.port ? `${a.bind}:${a.port}->${p.port}/tcp` : '' }))); };
for (const [id, age, url] of used(table(`
  nextcloud|212d|https://cloud.tidepool.example // jellyfin|188d| // vaultwarden|240d|https://vault.tidepool.example // uptime-kuma|240d| // gitea|96d|https://git.tidepool.example // postgres|96d|
  syncthing|61d| // freshrss|150d| // wordpress|33d|https://tidepool.example`))) { add(STORE.find((m) => m.id === id), { url, installed: back(age) }); bring(id, back(['wordpress', 'gitea'].includes(id) ? '4d' : '9d')); }
if (!EMPTY) {
  const box = (name, v) => Object.assign(boxes.find((b) => b.name === name), v), other = (name, image, project, st, since, port) => boxes.push({ id: hex(12), name, image, project, state: st, since: back(since), port, ports: port ? `127.0.0.1:${port}->${port}/tcp` : '' });
  box('praxel-freshrss-app-1', { state: 'exited', since: back('16d') }); box('praxel-wordpress-app-1', { state: 'restarting' }); box('praxel-uptime-kuma-app-1', { health: 'healthy' });
  other('mosquitto', 'eclipse-mosquitto:2', 'sensors', 'running', '9d', 1883); other('old-portainer', 'portainer/portainer-ce:2.21.5', null, 'exited', '140d'); other('praxel-p-tide-tables-3f1c-live', 'praxel-p-tide-tables-3f1c:v4', null, 'running', '2.3d', 8301); other('praxel-p-tide-tables-3f1c-staging', 'praxel-p-tide-tables-3f1c:v5', null, 'running', '1.1d', 8302);
  add(STORE.find((m) => m.id === 'mealie')); apps.get('mealie').kept = true; // uninstalled, but its data is still here
}
const span = (s) => (s < 60 ? `${s} seconds` : s < 120 ? 'About a minute' : s < HOUR ? `${Math.floor(s / 60)} minutes` : s < 2 * HOUR ? 'About an hour' : s < 2 * DAY ? `${Math.floor(s / HOUR)} hours` : s < 14 * DAY ? `${Math.floor(s / DAY)} days` : s < 60 * DAY ? `${Math.floor(s / DAY / 7)} weeks` : `${Math.floor(s / DAY / 30)} months`);
const status = (b) => (b.state === 'running' ? `Up ${span(now() - b.since)}${b.health ? ` (${b.health})` : ''}` : b.state === 'restarting' ? `Restarting (1) ${now() % 50 + 2} seconds ago` : `Exited (0) ${span(now() - b.since)} ago`);
let unused = used([['louislam/uptime-kuma', '1', '431MB', '5 months ago'], ['<none>', '<none>', '312MB', '7 weeks ago'], ['nextcloud', '<none>', '1.31GB', '3 months ago']]);

// ---- Programs, services and the log ----
// app | user | names | MB | processor % | command. "used" is what a new server does not run, = means the same as the name.
const PROGRAMS = table(`
  |root|systemd|14|.1|/sbin/init // |root|kthreadd ksoftirqd/0 rcu_preempt kswapd0 jbd2/sda1-8 kworker/0:2-events kworker/u8:3-writeback|0|.1|
  |root|systemd-journald systemd-udevd systemd-logind|21|.1|/usr/lib/systemd/= // |=|systemd-network systemd-resolve|11|.1|/usr/lib/systemd/=d // |root|cron multipathd snapd|18|.1|/usr/sbin/=
  |=|polkitd rsyslogd chronyd|8|.1|/usr/sbin/= // |messagebus|dbus-daemon|6|0|@dbus-daemon --system --address=systemd: --nofork --nopidfile --systemd-activation --syslog-only
  |root|unattended-upgr|22|0|/usr/bin/python3 /usr/share/unattended-upgrades/unattended-upgrade-shutdown --wait-for-signal // |root|sshd|8|0|sshd: /usr/sbin/sshd -D [listener] 0 of 10-100 startups
  |root|containerd|47|.4|/usr/bin/containerd // |root|dockerd|98|.7|/usr/bin/dockerd -H fd:// --containerd=/run/containerd/containerd.sock // |root|praxel-os|23|.5|/usr/local/bin/praxel-os
  |snap_daemon|agent|26|.2|/snap/oracle-cloud-agent/114/agent // used|root|fail2ban-server|31|.3|/usr/bin/python3 /usr/bin/fail2ban-server -xf start
  used|root|tailscaled|61|.6|/usr/sbin/tailscaled --state=/var/lib/tailscale/tailscaled.state --socket=/run/tailscale/tailscaled.sock --port=41641 // used|ubuntu|bash tmux|5|0|-=
  used|1883|mosquitto|6|.1|/usr/sbin/mosquitto -c /mosquitto/config/mosquitto.conf // used|1000|node|64|.3|node server.js // nextcloud|www-data|apache2 apache2 apache2 apache2|81|.6|apache2 -DFOREGROUND
  nextcloud|999|mariadbd|213|1.1|mariadbd --transaction-isolation=READ-COMMITTED --log-bin=binlog --binlog-format=ROW // jellyfin|root|jellyfin|604|1.8|/jellyfin/jellyfin --ffmpeg=/usr/lib/jellyfin-ffmpeg/ffmpeg
  jellyfin|root|ffmpeg|176|15|/usr/lib/jellyfin-ffmpeg/ffmpeg -analyzeduration 200M -i file:/media/Films/The Ferryman's Daughter (2019).mkv -c:v copy -c:a aac -f hls /cache/transcodes/7f31c2.m3u8
  vaultwarden|root|vaultwarden|36|.1|/vaultwarden // uptime-kuma|root|node|141|.8|node server/server.js // gitea|1000|gitea|172|.5|/usr/local/bin/gitea web // postgres|70|postgres|31|.2|postgres
  postgres|70|postgres|14|.1|postgres: checkpointer // postgres|70|postgres|12|.1|postgres: walwriter // postgres|70|postgres|19|.3|postgres: tides tides 172.22.0.1(51844) idle
  syncthing|1000|syncthing|118|.9|/bin/syncthing serve --no-browser // wordpress|999|mariadbd|149|.4|mariadbd`).filter(([app]) => app !== 'used' || !EMPTY).flatMap(([app, user, names, mb, cpu, cmd]) => names.split(' ').map((name) => ({ app: app.replace('used', ''), user: user === '=' ? name : user, name: name.slice(0, 15), mb: +mb, cpu: +cpu, cmd: cmd.replace(/=(?=d?$)/, name) })))
  .map((p, i) => ({ ...p, pid: i ? i * 61 + Math.floor(roll(i, 40) * 50) + (p.app ? 4200 : 0) : 1 }));
const killed = new Set();
function processes() {
  const t = now(), busy = .5 + load(t).cpu / 34, shims = boxes.filter((b) => b.state === 'running').map((b) => ({ user: 'root', name: 'containerd-shim', mb: 12, cpu: .1, pid: 9000 + seed(b.id) % 40000, cmd: `/usr/bin/containerd-shim-runc-v2 -namespace moby -id ${hex(64, b.id)} -address /run/containerd/containerd.sock` }));
  return [...PROGRAMS.filter((p) => !p.app || ['running', 'partial'].includes(state(p.app))), ...shims].filter((p) => !killed.has(p.pid)).map((p) => { const cpu = tenth(p.cpu * busy * (.4 + 1.2 * drift(t, 19, p.pid))); return { pid: p.pid, name: p.name, state: cpu > 4 ? 'R' : 'S', user: p.user, mem: Math.round(p.mb * MB * (.97 + .06 * drift(t, 90, p.pid))), cpu, cmd: p.cmd }; }).sort((a, b) => b.cpu - a.cpu || b.mem - a.mem);
}
const services = table(`
  running|enabled|cron=Regular background program processing daemon|ssh=OpenBSD Secure Shell server|docker=Docker Application Container Engine|containerd=containerd container runtime|praxel-os=PraxelOS|rsyslog=System Logging Service|chrony=chrony, an NTP client/server
  running|enabled|unattended-upgrades=Unattended Upgrades Shutdown|systemd-networkd=Network Configuration|systemd-resolved=Network Name Resolution|multipathd=Device-Mapper Multipath Device Controller|snapd=Snap Daemon|serial-getty@ttyAMA0=Serial Getty on ttyAMA0
  running|static|systemd-journald=Journal Service|systemd-logind=User Login Management|systemd-udevd=Rule-based Manager for Device Events and Files|dbus=D-Bus System Message Bus|polkit=Authorization Manager|user@1001=User Manager for UID 1001
  exited|enabled|apparmor=Load AppArmor profiles|netfilter-persistent=netfilter persistent configuration|keyboard-setup=Set the console keyboard layout|cloud-init=Cloud-init: Network Stage
  dead|static|apt-daily=Daily apt download activities|apt-daily-upgrade=Daily apt upgrade and clean activities|logrotate=Rotate log files|man-db=Daily man-db regeneration|fstrim=Discard unused blocks on filesystems from /etc/fstab
  dead|disabled|rsync=fast remote file copy program daemon|nftables=nftables${used(`|smbd=Samba SMB Daemon
  running|enabled|tailscaled=Tailscale node agent|fail2ban=Fail2Ban Service
  failed|enabled|photo-index=Rebuild the photo index`, '')}`).flatMap(([sub, boot, ...l]) => l.map((x) => { const [name, ...about] = x.split('='); return { name: `${name}.service`, active: { failed: 'failed', dead: 'inactive' }[sub] || 'active', sub, boot, about: about.join('=') }; })).sort((a, b) => a.name.localeCompare(b.name));
// unit | program | words. A ! marks an error.
const LOG = table(`
  ssh|sshd|Accepted publickey for ubuntu from 100.101.22.8 port {port} ssh2: ED25519 SHA256:mJr1vQ0c7sXwN4yTqkzL8dPfB2hUoGe9RaViS6tZxKE
  ssh|sshd|Connection closed by authenticating user root {ip} port {port} [preauth]
  ssh|sshd|Invalid user {who} from {ip} port {port}
  ssh|sshd|!error: kex_exchange_identification: Connection closed by remote host
  cron|CRON|pam_unix(cron:session): session opened for user root(uid=0) by root(uid=0)
  cron|CRON|(root) CMD (test -x /usr/sbin/anacron || run-parts --report /etc/cron.hourly)
  systemd-resolved|systemd-resolved|Using degraded feature set UDP instead of UDP+EDNS0 for DNS server 169.254.169.254.
  systemd-logind|systemd-logind|New session {n} of user ubuntu.
  unattended-upgrades|unattended-upgrade|No packages found that can be upgraded unattended and no pending auto-removals${used(`
  fail2ban|fail2ban-server|[sshd] Found {ip}
  fail2ban|fail2ban-server|[sshd] Ban {ip}
  tailscaled|tailscaled|magicsock: disco: node [kX3wP] d:9b1f04c2a7e1 now using 192.0.2.61:41641
  docker|dockerd|time="{iso}" level=info msg="ignoring event" module=libcontainerd namespace=moby topic=/tasks/delete type="*events.TaskDelete"
  docker|dockerd|!time="{iso}" level=error msg="restartmanager wait error: container praxel-wordpress-app-1 exited with code 1"
  photo-index|photo-index.sh|!cannot read /srv/media/Photos/2019/IMG_2041.HEIC: No such file or directory
  photo-index|systemd|!photo-index.service: Failed with result 'exit-code'.`, '')}`);
const iso = (t) => { const off = -new Date(t * 1000).getTimezoneOffset(), two = (n) => String(Math.floor(Math.abs(n))).padStart(2, '0'); return `${new Date((t + off * 60) * 1000).toISOString().slice(0, 19)}${off < 0 ? '-' : '+'}${two(off / 60)}:${two(off % 60)}`; };
function journal(unit = '', errors = false) {
  const name = unit.replace(/\.service$/, ''), rows = LOG.filter(([u, , text]) => (!unit || u === name) && (!errors || text[0] === '!')), calm = rows.filter((r) => r[2][0] !== '!'), every = unit ? 1700 : errors ? 9000 : 43, out = [];
  if (!rows.length) { const about = services.find((s) => s.name === unit)?.about; return about && !errors ? `${iso(BOOT + 6)} ${NAME} systemd[1]: Starting ${unit} - ${about}...\n${iso(BOOT + 7)} ${NAME} systemd[1]: Started ${unit} - ${about}.` : ''; }
  for (let i = Math.floor(now() / every) - 260; ; i++) {
    const t = Math.floor((i + roll(i, 1)) * every), from = calm.length && roll(i, 3) > .04 ? calm : rows, [, tag, text] = from[Math.floor(roll(i, 2) * from.length)], n = (k, lo, hi) => Math.floor(lo + roll(i, k) * (hi - lo));
    if (t > now()) return out.join('\n');
    const fill = { port: n(7, 32768, 60999), n: n(9, 100, 900), iso: iso(t), who: ['admin', 'oracle', 'pi', 'test', 'deploy'][n(8, 0, 5)], ip: `${['198.51.100', '203.0.113', '192.0.2'][n(5, 0, 3)]}.${n(6, 2, 250)}` };
    if (t > BOOT) out.push(`${iso(t)} ${NAME} ${tag}[${n(4, 900, 90000)}]: ${text.replace(/^!/, '').replace(/\{(\w+)\}/g, (_, k) => fill[k])}`);
  }
}
let cron = used(`# minute hour day month weekday command
MAILTO=""
15 3 * * * /home/ubuntu/scripts/send-photos-to-attic.sh
*/10 * * * * curl -fsS -m 10 https://status.tidepool.example/ping/balcony > /dev/null
0 7 * * 1 docker image prune -f --filter "until=720h"
#off 0 22 * * * /usr/bin/systemctl start photo-index.service
@reboot /usr/bin/tmux new -d -s garden
`, '');

// ---- Files ----
const month = (n) => { const d = new Date(START * 1000); d.setDate(12); d.setMonth(d.getMonth() - n); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`; };
const TEXT = {
  'todo.txt': '[x] Move the photo copy to three at night\n[ ] Label the two spare disks\n[ ] Ask next door about the gate motor\n[ ] Renew the domain before February\n',
  'Planting plan.md': '# Balcony, next spring\n\nThe north rail gets sun from 7 to 11. Everything that sulks in the heat goes there.\n\n| Pot | What | Sow |\n|---|---|---|\n| Long box | Spinach, then beans | 10 January |\n| Blue drum | Tomato, two plants at most | 20 January |\n| Old sink | Mint. Keep it alone. | any time |\n\nLast year the beans climbed the washing line. Put the net up first.\n',
  'Seeds to order.csv': 'item,packets,price\nCherry tomato,2,45\nLong bean,3,30\nRed amaranth,1,25\nMarigold,2,20\n',
  'Reading list.md': '# To read\n\n- The one about lighthouse keepers (lent to Anu, ask for it back)\n- Soil, second edition\n- Bridges of the Western Ghats\n\n# Done\n\n- A short history of rope. Better than it sounds.\n',
  'Grandma\'s fish pie.md': '# Grandma\'s fish pie\n\n1. Boil the potatoes in their skins.\n2. Fry leeks in butter until the edges brown.\n3. Two spoons flour, then milk, a little at a time. Low flame, or it burns.\n4. Peas, dill, salt, half a lemon.\n5. Fish goes in last. Never stir, only turn the pot. Mash on top, 40 minutes in the oven.\n\nTastes right on the second day.\n',
  'Crème caramel without an oven.md': '# Crème caramel without an oven\n\nThree eggs, half a litre of milk, five spoons of sugar.\n\nSteam it on the lowest flame for 35 minutes with a cloth under the lid, so no water drips on it.\nLeave it overnight. Do not check on it.\n',
  'Sourdough log.csv': 'date,water %,hours,oven,result\n03 Nov,68,14,230,flat\n10 Nov,70,16,240,better\n17 Nov,70,18,245,good ear\n01 Dec,72,18,245,best so far\n',
  'Letters from the tide gauge.txt': 'I have been asked to write down what the gauge does on days when nothing happens.\n\nAt six the float is low and the pen draws a line as flat as a table. By nine it has begun to climb, a hair at a time, and if you look away you miss it. The ferry comes at ten and leaves a small tooth in the paper. The noon boat leaves two.\n\nMy father kept this same drum. He wound it on Sundays, after lunch, with the radio on. He used to say the sea never repeats itself but it does like to rhyme.\n\nIn the year of the big flood the pen went off the top of the sheet and drew on the brass for eleven hours. We never cleaned the brass.\n\nToday: low at 6.12, high at 12.31. One tooth, then two. Nothing else to report.\n',
  'Notes on knots.txt': 'Bowline: the rabbit comes out of the hole, goes round the tree, and back down.\n\nClove hitch: quick, and lets go when you least want it to.\n\nTrucker\'s hitch: for everything on the roof of the car.\n',
  'README.md': '# Tide tables\n\nA page with today\'s high and low water for our jetty. It reads the port office table once a day and keeps it in Postgres.\n\n    npm start\n\nPort 3000. Set DATABASE_URL first.\n',
  'secret.key': 'This practice server has no secrets, so this is not a key.\n',
  Dockerfile: 'FROM node:24-alpine\nWORKDIR /app\nCOPY . .\nUSER node\nEXPOSE 3000\nCMD ["node", "server.js"]\n', 'package.json': '{\n  "name": "tide-tables",\n  "version": "1.4.0",\n  "type": "module",\n  "scripts": { "start": "node server.js" }\n}\n',
  'server.js': 'import { createServer } from \'node:http\';\nimport { today } from \'./tides.js\';\n\ncreateServer(async (req, res) => {\n  if (req.url === \'/health\') return res.end(\'ok\');\n  res.setHeader(\'content-type\', \'text/html; charset=utf-8\');\n  res.end(await today());\n}).listen(3000);\n',
  'tides.js': 'const JETTY = { lat: 54.2, lon: 7.9, offset: 14 }; // minutes after the port\n\nexport async function today() {\n  const rows = await table(new Date());\n  return rows.map((r) => `<li>${r.kind} water at ${r.time}, ${r.metres} m</li>`).join(\'\');\n}\n',
  'send-photos-to-attic.sh': '#!/bin/sh\n# Copies new photos to the machine in the attic. Nothing is ever deleted there.\nset -eu\nrsync -a --ignore-existing /srv/media/Photos/ attic:/volume/photos/\necho "$(date -Is) done" >> "$HOME/.photos.log"\n',
  'photo-index.sh': '#!/bin/sh\nset -eu\nfind /srv/media/Photos -type f -newer /var/lib/photo-index/stamp -print0 | xargs -0 -r exiftool -csv >> /var/lib/photo-index/new.csv\ntouch /var/lib/photo-index/stamp\n',
  '.bashrc': '# Only for terminals somebody types in\ncase $- in *i*) ;; *) return;; esac\nHISTSIZE=5000\nalias ll=\'ls -lah\'\nalias dc=\'docker compose\'\n', '.profile': 'if [ -f "$HOME/.bashrc" ]; then . "$HOME/.bashrc"; fi\n', '.gitconfig': '[user]\n\tname = Meera\n\temail = meera@tidepool.example\n[pull]\n\trebase = true\n',
  hostname: `${NAME}\n`, timezone: 'Europe/Berlin\n', hosts: `127.0.0.1 localhost\n127.0.1.1 ${NAME}\n100.82.14.22 attic\n100.82.14.31 greenhouse\n`, 'os-release': 'PRETTY_NAME="Ubuntu 24.04.3 LTS"\nNAME="Ubuntu"\nVERSION_ID="24.04"\nID=ubuntu\nID_LIKE=debian\n', 'resolv.conf': 'nameserver 127.0.0.53\noptions edns0 trust-ad\nsearch vcn.oraclevcn.com\n',
  fstab: 'LABEL=cloudimg-rootfs  /           ext4  discard,errors=remount-ro  0 1\nLABEL=media            /srv/media  ext4  defaults,_netdev,nofail    0 2\n', sshd_config: 'Include /etc/ssh/sshd_config.d/*.conf\nPasswordAuthentication no\nPermitRootLogin no\nX11Forwarding no\nSubsystem sftp /usr/lib/openssh/sftp-server\n',
  'daemon.json': '{\n  "log-driver": "local",\n  "log-opts": { "max-size": "20m" }\n}\n', 'praxel-os.env': 'PRAXEL_LISTEN=127.0.0.1:7700\n', 'photo-index.service': '[Unit]\nDescription=Rebuild the photo index\n\n[Service]\nType=oneshot\nUser=ubuntu\nExecStart=/home/ubuntu/scripts/photo-index.sh\n\n[Install]\nWantedBy=multi-user.target\n',
  'index.html': '<!doctype html>\n<meta charset="utf-8">\n<title>Back soon</title>\n<p>The site is being moved. Try again after lunch.</p>\n', 'robots.txt': 'User-agent: *\nDisallow: /wp-admin/\n', authorized_keys: 'ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIHk2Zr0demo0demo0demo0demo0demo0demo0demo0demo meera@laptop\n',
};
// Each line is a folder, then what is in it. Sizes and dates follow from the names.
const BARE = `
  /home/ubuntu|.bashrc|.profile // /home/ubuntu/.ssh|authorized_keys // /etc|fstab|hostname|hosts|os-release|praxel-os.env|resolv.conf|timezone // /etc/ssh|sshd_config // /etc/docker|daemon.json
  /var/log|auth.log|kern.log|syslog // /var/log/apt|history.log // ${DATA}|secret.key // ${DATA}/apps\n/srv\n/opt\n/root\n/tmp\n/usr/bin\n/usr/lib\n/usr/share\n/boot\n/mnt`;
const FOLDERS = `${BARE}
  /home/ubuntu|.gitconfig|todo.txt // /home/ubuntu/Books|Letters from the tide gauge.txt|Notes on knots.txt // /home/ubuntu/Documents|Reading list.md|Water heater manual.pdf
  /home/ubuntu/Documents/Balcony garden|Planting plan.md|Seeds to order.csv
  /home/ubuntu/Documents/House|Electricity bill ${month(1)}.pdf|Rental agreement, both pages, signed and scanned at the copy shop (final version).pdf|Inventory.xlsx
  /home/ubuntu/Documents/Recipes|Grandma's fish pie.md|Crème caramel without an oven.md|Sourdough log.csv
  /home/ubuntu/Downloads|ubuntu-24.04.3-live-server-arm64.iso|Ferry tickets.pdf|fonts-from-the-printer.zip|IMG_0412 street stall.jpg
  /home/ubuntu/Music/The Slow Trams, Last stop before rain|01 Platform three.mp3|02 Umbrella season.mp3|03 Tin roof.mp3|04 The conductor sleeps.mp3
  /home/ubuntu/Music/Kitchen radio|Kettle on.mp3|Onions, then garlic.mp3|Sunday, slowly.mp3
  /home/ubuntu/Photos/${month(4)} Ridge walk|Above the clouds at six.jpg|Fog on the top road.jpg|Hut below the ridge.jpg|Last light, east side.jpg|Long way down.jpg|The hill behind the school.jpg
  /home/ubuntu/Photos/${month(1)} Harbour|Ferry at dusk.jpg|Nets drying by the boats.jpg|Market stall before opening.jpg|Old boat, new paint.jpg|Fruit stall on the corner.jpg
  /home/ubuntu/Projects/tide-tables|Dockerfile|README.md|package.json|server.js|tides.js
  /home/ubuntu/Videos|Boat race from the bridge.mp4|Grandma tells the flood story (camera 2, full length, sound fixed).mp4|Kite festival.webm|Evening ferry.jpg|Hills from the bus.jpg
  /home/ubuntu/scripts|photo-index.sh|send-photos-to-attic.sh // /srv/media/Films|The Ferryman's Daughter (2019).mkv|Monsoon Timetable (2008).mkv|Eleven Kilometres (2022).mkv
  /srv/media/Shows/Night Bus/Season 1|S01E01 Depot.mkv|S01E02 The wrong stop.mkv|S01E03 Diesel.mkv // /srv/media/Photos/2019|IMG_2039 river boats.jpg|IMG_2040 hills.jpg // /srv/www|index.html|robots.txt
  /etc/systemd/system|photo-index.service // /var/log|syslog.1|syslog.2.gz|dpkg.log`;
const ATTIC = `
  /home/meera|.bashrc|.profile|Reading list.md // /volume/photos/2019|IMG_2039 river boats.jpg|IMG_2040 hills.jpg|IMG_2041 stall.jpg // /volume/films|Monsoon Timetable (2008).mkv|Eleven Kilometres (2022).mkv
  /volume/copies|lighthouse-${month(1)}.tar.gz|lighthouse-${month(0)}.tar.gz // /etc|hosts|timezone\n/srv\n/var/log|syslog`;
const WEIGHT = { jpg: 1.9, pdf: .7, mp3: 4.6, mp4: 640, webm: 96, mkv: 2900, iso: 2760, zip: 12, xlsx: .05, gz: 41 }; // MB
const kind = (p) => posix.extname(p).slice(1).toLowerCase();
const wordsOf = (p, f) => f.text ?? (p.startsWith('/var/log/') && kind(p) !== 'gz' ? `${journal()}\n` : null);
/** A tree is a map from path to { dir, size, mtime, mode, owner, text or data }. */
function plant(rows) {
  const t = new Map(), old = (p) => { const m = /(20\d\d)-(\d\d) /.exec(p); return m ? Math.min(START - 900, Date.UTC(+m[1], +m[2] - 1, 3 + roll(seed(p), 2) * 22, 4, 7) / 1000) : START - Math.floor(roll(seed(p), 1) ** 2 * 260 * DAY) - 700; };
  const own = (p) => (p.startsWith('/volume/') ? 'meera' : /^\/home\/(\w+)/.exec(p)?.[1] || 'root');
  const dir = (p) => { if (t.has(p)) return; if (p !== '/') dir(posix.dirname(p)); t.set(p, { dir: true, size: 4096, mtime: old(p), mode: /\.ssh$|^\/root$/.test(p) ? '700' : p === '/tmp' ? '1777' : '755', owner: own(p) }); };
  for (const [at, ...names] of table(rows)) { dir(at); for (const n of names) { const p = posix.join(at, n), x = TEXT[n]; t.set(p, { size: x != null ? Buffer.byteLength(x) : Math.round((WEIGHT[kind(n)] ?? .4) * MB * (.6 + roll(seed(p)) * .8)), mtime: old(p), mode: n.endsWith('.sh') ? '755' : at.endsWith('.ssh') ? '600' : '644', owner: own(p), text: x }); } }
  return t;
}
const files = plant(used(FOLDERS, BARE)), trees = { attic: plant(ATTIC) }, trash = [];

// ---- Pictures, songs and papers, so previews have something to show ----
/** A flat little print in the place of a photograph. The name picks what is on it. */
function picture(path) {
  const name = posix.basename(path), s = seed(name), r = (n, lo = 0, hi = 1) => Math.round((lo + roll(s, n) * (hi - lo)) * 100) / 100, [sky, sun, a, b, c] = [['#EBB99A', '#C24A32', '#B5BF93', '#7E8F55', '#2C5648'], ['#CFE0DE', '#FBF6EA', '#8DB9C6', '#23607E', '#1D2529'], ['#E8CF9A', '#E3A136', '#D9855B', '#C24A32', '#5A3A2E'], ['#8DB9C6', '#FBF6EA', '#B5BF93', '#2C5648', '#1D2529']][Math.floor(r(1, 0, 3.99))];
  const path_ = (d, f) => `<path fill="${f}" d="${d}"/>`, box = (x, y, w, h, f) => path_(`M${x} ${y}h${w}v${h}h${-w}z`, f), ball = (x, y, q, f) => `<circle cx="${x}" cy="${y}" r="${q}" fill="${f}"/>`, many = (n, f) => Array.from({ length: n }, (_, i) => f(i)).join('');
  const ridge = (y, up, salt, f) => path_(`M0 800V${y}${many(13, (i) => `L${i * 100} ${Math.round(y - up * drift(i, 2.2, s + salt))}`)}V800Z`, f), at = r(2, 260, 940), back_ = box(0, 0, 1200, 800, sky) + ball(at, r(3, 160, 300), r(4, 60, 120), sun);
  const art = /boat|ferry|harbour|river/i.test(name) ? back_ + ridge(440, 70, 4, a) + box(0, 440, 1200, 360, b) + many(9, (i) => box(r(20 + i, 0, 1000), 470 + i * 36, r(40 + i, 60, 260), 5, sky)) + path_(`M${at - 180} 560h360l-60 74h-250z`, c) + path_(`M${at} 540V300l130 240zM${at - 14} 540V340l-90 200z`, sun)
    : /stall|market/i.test(name) ? box(0, 0, 1200, 800, sky) + box(120, 250, 960, 550, a) + many(8, (i) => path_(`M${120 + i * 120} 200h120v150q-60 60-120 0z`, i % 2 ? '#FBF6EA' : '#C24A32')) + box(160, 560, 880, 240, c) + many(14, (i) => ball(220 + i * 58, 548 - (i % 3) * 16, 32, ['#E3A136', '#D9855B', '#7E8F55'][Math.floor(r(60 + i, 0, 2.99))]))
      : back_ + ridge(430, 190, 1, a) + ridge(560, 200, 2, b) + ridge(700, 170, 3, c);
  return Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 800" width="1200" height="800">${art}</svg>`);
}
/** Half a minute of soft plucked notes as a WAV file. */
function song(path) {
  const s = seed(path), rate = 11025, n = rate * 34, mix = new Float32Array(n), out = Buffer.alloc(44 + n * 2), scale = [0, 3, 5, 7, 10, 12, 15], root = 130 + roll(s) * 90, step = .3 + roll(s, 1) * .25;
  for (let k = 0; k * step < 32; k++) { const at = Math.floor(k * step * rate), f = 2 * Math.PI * root * 2 ** (scale[Math.floor(roll(s + k, 2) * 7)] / 12) / rate; for (let i = 0; i < rate * 1.5 && at + i < n; i++) mix[at + i] += Math.sin(f * i) * Math.exp(-i / rate * 3.5) * .3 * Math.min(1, i / 60); }
  out.write('RIFF', 0); out.writeUInt32LE(36 + n * 2, 4); out.write('WAVEfmt ', 8); [[16, 4], [1, 2], [1, 2], [rate, 4], [rate * 2, 4], [2, 2], [16, 2]].reduce((at, [v, size]) => out.writeUIntLE(v, at, size), 16); out.write('data', 36); out.writeUInt32LE(n * 2, 40);
  mix.forEach((v, i) => out.writeInt16LE(Math.round(clamp(v, -1, 1) * 28000), 44 + i * 2)); return out;
}
function paper(path) {
  const text = `BT /F1 22 Tf 60 760 Td (${posix.basename(path, '.pdf').normalize('NFD').replace(/[^ -~]|[()\\]/g, '')}) Tj ET`;
  return Buffer.from(`%PDF-1.4\n${['<</Type/Catalog/Pages 2 0 R>>', '<</Type/Pages/Kids[3 0 R]/Count 1>>', '<</Type/Page/Parent 2 0 R/MediaBox[0 0 595 842]/Contents 4 0 R/Resources<</Font<</F1 5 0 R>>>>>>', `<</Length ${text.length}>>stream\n${text}\nendstream`, '<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>'].map((o, i) => `${i + 1} 0 obj${o}endobj\n`).join('')}trailer<</Root 1 0 R/Size 6>>\n%%EOF`);
}
const PLAYS = { png: ['image/svg+xml', picture], jpg: ['image/svg+xml', picture], mp3: ['audio/wav', song], pdf: ['application/pdf', paper], mp4: ['video/mp4'], webm: ['video/webm'] };

// ---- Everything else ----
const EDGE = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36 Edg/142.0.0.0', PHONE = 'Mozilla/5.0 (Linux; Android 16; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Mobile Safari/537.36';
const PG = 'praxel-postgres-app-1', night = (d) => { const t = new Date(START * 1000); t.setHours(3, 12, 0, 0); return t / 1000 - (d + (t / 1000 > START)) * DAY; };
const activity = used([...table(`
  14m|login|${EDGE} // 52m|edit|${HOME}/Documents/Balcony garden/Planting plan.md // 1.4h|upload|${HOME}/Photos/${month(1)} Harbour/Ferry at dusk.jpg // 5h|service-restart|photo-index.service
  9h|login|${PHONE} // 1.2d|container-restart|praxel-wordpress-app-1 // 1.9d|dns|CNAME photos.tidepool.example tidepool.example // 2.3d|job|Release tide-tables // 2.4d|job|Build tide-tables for staging
  3.1d|rename|${HOME}/Photos/DCIM export // 4.2d|port-open|1883/tcp // 5d|cron|Scheduled tasks changed // 6.2d|addon-install|Music // 8d|user-add|anu // 11d|schedule-add|Backup of database ${PG}
  12d|job|Install updates // 16d|job|Stop FreshRSS // 19d|ai-provider|Ollama in the attic // 23.3d|power|reboot // 33d|job|Install WordPress`).map(([ago, action, detail]) => ({ t: back(ago), action, detail })), ...[0, 1, 2, 3, 4, 5, 6].flatMap((d) => [['Back up Nextcloud', 0], [`Back up database ${PG}`, 60]].map(([detail, s]) => ({ t: night(d) + s, action: 'job', detail })))]).sort((a, b) => b.t - a.t);
const note = (action, detail) => { activity.unshift({ t: now(), action, detail }); activity.splice(300); return { ok: true }; };
const plans = used([['app', 'nextcloud', null, 3, 7], ['database', PG, null, 3, 14], ['app', 'gitea', 0, 4, 4], ['settings', '', 0, 5, 8]]).map(([kind_, target, day, hour, keep]) => ({ id: hex(12), kind: kind_, target, day, hour, keep, last: night(0) }));
const copies = new Map(), placeOf = (k, target) => (k === 'app' ? target : k === 'settings' ? '_settings' : `_${k}-${target.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '')}`);
function keep(k, target, auto, when = now()) {
  const place = placeOf(k, target), file = `${k === 'app' ? target : k === 'settings' ? 'praxelos' : `${k}-${target.replace(/[^a-z0-9]+/gi, '-').replace(/^-|-$/g, '').toLowerCase()}`}-${auto ? 'auto-' : ''}${when}${k === 'database' ? '.sql.gz' : '.tar.gz'}`, path = `${DATA}/backups/${place}/${file}`;
  const c = { file, path, size: Math.round(({ nextcloud: 2300, gitea: 310, vaultwarden: 14, _settings: .05 }[place] || 8.4) * MB * (1 - (START - when) / DAY * .003)), auto, when };
  copies.set(place, [c, ...(copies.get(place) || [])].sort((a, b) => b.when - a.when)); files.set(path, { size: c.size, mtime: when, mode: '600', owner: 'root' });
}
if (!EMPTY) { for (const d of [0, 1, 2, 3, 4, 5, 6]) { keep('app', 'nextcloud', true, night(d)); keep('database', PG, true, night(d) + 60); } for (const d of [2, 9, 16]) { keep('app', 'gitea', true, night(d) + HOUR); keep('settings', '', true, night(d) + 2 * HOUR); } keep('app', 'vaultwarden', false, back('19h')); }
const limits = { cpu: 95, mem: 92, disk: 85 }, channels = used([{ id: hex(12), kind: 'ntfy', to: 'https://ntfy.tidepool.example/house', server: '', user: '' }, { id: hex(12), kind: 'email', to: 'meera@tidepool.example', server: 'smtps://smtp.tidepool.example:465', user: 'server@tidepool.example' }]);
const inbox = used(table(`
  47m|error|Greenhouse is not answering|Open PraxelOS to see more.|servers
  5h|error|photo-index.service has failed|Open PraxelOS to see more.|services
  1.2d|ok|Solved|Memory on Attic is above 92%|servers
  2.1d|warning|Disk /srv/media is 87% full|Open PraxelOS to see more.|monitor
  5.4d|warning|The certificate of git.tidepool.example ends in 13 days|Open PraxelOS to see more.|domains
  6d|ok|Solved|Greenhouse is not answering|servers`)).map(([ago, level, title, text, open]) => ({ t: back(ago), level, title, text, open }));
const people = [{ name: 'ubuntu', id: 1001, admin: true, me: true }, ...used([{ name: 'meera', id: 1002, admin: true }, { name: 'anu', id: 1003 }, { name: 'guest', id: 1004, blocked: true }])].map((u) => ({ admin: false, me: false, home: `/home/${u.name}`, blocked: false, password: false, ...u }));
const keys = [['meera@laptop', 'ssh-ed25519'], ...used([['meera@phone', 'ssh-ed25519'], ['attic copy job', 'ssh-rsa']])].map(([name, kind_]) => ({ print: `SHA256:${createHash('sha256').update(name).digest('base64').slice(0, 43)}`, name, kind: kind_ }));
let zones = used([{ id: hex(32, 'z1'), name: 'tidepool.example', status: 'active' }, { id: hex(32, 'z2'), name: 'balcony-notes.example', status: 'pending' }]);
const records = { [hex(32, 'z1')]: table(`
  A|tidepool.example|203.0.113.41|1 // A|lighthouse.tidepool.example|203.0.113.41| // CNAME|cloud.tidepool.example|tidepool.example|1 // CNAME|git.tidepool.example|tidepool.example|1
  CNAME|photos.tidepool.example|tidepool.example|1 // CNAME|vault.tidepool.example|tidepool.example|1 // MX|tidepool.example|mx1.mail.example|
  TXT|_dmarc.tidepool.example|v=DMARC1; p=quarantine; rua=mailto:post@tidepool.example| // TXT|tidepool.example|v=spf1 include:_spf.mail.example ~all|`).map(([type, name, content, proxied]) => ({ id: hex(32), type, name, content, proxied: !!proxied, ttl: 1 })) };
const cert = (host, days) => ({ host, t: now(), until: START + Math.round(days * DAY), issuer: 'Let\'s Encrypt', trusted: true }), certs = used([['tidepool.example', 61], ['cloud.tidepool.example', 61], ['vault.tidepool.example', 74], ['git.tidepool.example', 7.6]]).map((c) => cert(...c));
const projects = used([{ id: 'tide-tables-3f1c', name: 'tide-tables', repo: 'https://git.tidepool.example/meera/tide-tables.git', branch: 'main', inner: 3000, live_port: 8301, staging_port: 8302, staging: 'v5', live: 'v4',
  versions: [['v5', '3f9c1ab Show low water first', '1.1d'], ['v4', 'b07d2e4 Count minutes after the port, not before', '2.4d'], ['v3', '91aa6c0 Bigger numbers for the jetty screen', '20d']].map(([tag, commit, ago]) => ({ tag, commit, when: back(ago) })), env: 'DATABASE_URL=postgres://tides:tides@172.17.0.1:8212/tides\nJETTY=north\n' }]);
const box = (name) => (boxes.find((b) => b.name === name)?.state === 'running' ? 'running' : 'stopped'), project = ({ env: _, ...p }) => ({ ...p, live_state: box(`praxel-p-${p.id}-live`), staging_state: box(`praxel-p-${p.id}-staging`) });
const hosts = used([{ id: 'attic', name: 'Attic', user: 'meera', host: '100.82.14.22', port: 22, auth: 'key' }, { id: 'greenhouse', name: 'Greenhouse', user: 'pi', host: '100.82.14.31', port: 22, auth: '' }]);
let sshKey = used('ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIJ4demo1demo1demo1demo1demo1demo1demo1demo1 praxelos', null);
const probe = (h, t = now()) => { const n = load(t - 4000 - seed(h.id) % 9000, 0); return { load: Math.round(n.cpu * 3) / 100, cores: 4, cpu: Math.round(n.cpu * .75), mem: Math.round(n.mem * .7), mem_total: 8 * GB, disk: 71, disk_total: 3.6e12, uptime: t - back('61d'), rx: (t - 1.7e9) * 41000, tx: (t - 1.7e9) * 96000 }; };
function fleet() {
  return hosts.map((h) => { const t = now(), past = Array.from({ length: 60 }, (_, i) => { const p = probe(h, t - (59 - i) * MIN); return { cpu: p.cpu, mem: p.mem, disk: p.disk }; }), n = load(t - 7000);
    return { id: h.id, name: h.name, state: h.id === 'greenhouse' ? { history: past.slice(0, 13), t, down: 47, error: 'ssh: connect to host 100.82.14.31 port 22: Connection timed out' } : { history: past, t, now: probe(h), rx: n.rx, tx: n.tx, down: 0, error: null } }; });
}
let packages = [...table(`
  libssl3t64|3.0.13-0ubuntu3.7|3.0.13-0ubuntu3.6|1 // openssl|3.0.13-0ubuntu3.7|3.0.13-0ubuntu3.6|1 // python3.12-minimal|3.12.3-1ubuntu0.10|3.12.3-1ubuntu0.8|1
  linux-image-oracle|6.14.0-1019.19~24.04.1|6.14.0-1018.18~24.04.1|1 // containerd.io|2.2.0-2~ubuntu.24.04~noble|2.1.5-1~ubuntu.24.04~noble|
  docker-ce|5:29.1.2-1~ubuntu.24.04~noble|5:28.5.2-1~ubuntu.24.04~noble| // snapd|2.73+ubuntu24.04|2.72+ubuntu24.04|`), ...used([['tailscale', '1.92.3', '1.90.9', '']])].map(([name, to, from, security]) => ({ name, to, from, security: !!security })), reboot = false;
const rules = [{ port: '22', proto: 'tcp', mine: false }, ...used([{ port: '80', proto: 'tcp', mine: true }, { port: '443', proto: 'tcp', mine: true }, { port: '1883', proto: 'tcp', mine: true }])];
const providers = used([{ id: 'attic', name: 'Ollama in the attic', base: 'http://100.82.14.22:11434/v1', model: 'qwen3:4b', price_in: 0, price_out: 0 }, { id: 'openrouter', name: 'OpenRouter', base: 'https://openrouter.ai/api/v1', model: 'mistralai/mistral-small-3.2', price_in: .1, price_out: .3 }]);
const spent = { month: +month(0).replace('-', ''), total: used(1.84, 0), budget: used(5, 0), models: used([{ model: 'mistralai/mistral-small-3.2', in: 1840200, out: 412600, cost: 1.84, calls: 163 }, { model: 'qwen3:4b', in: 402100, out: 98300, cost: 0, calls: 57 }]) };
const chats = used([['What is filling the media disk?', '26m', [['user', 'My media disk is at 87%. How do I see what takes the space without waiting an hour?'], ['assistant', 'Ask for one level at a time, largest last:\n\n```\ndu -xh --max-depth=1 /srv/media | sort -h\n```\n\n- `-x` stays on that disk, so it does not wander into other mounts\n- `--max-depth=1` lists the first folders only\n\nWhen one stands out, run it again inside that folder. Films are the usual answer.'], ['user', 'Films, 91 GB. Can I shrink them without losing the good ones?'], ['assistant', 'Yes, but start with what you will never miss:\n\n1. Look for the same film twice, often a 1080p and a 4K copy.\n2. Move the ones you watched to the machine in the attic. It has 1 TB free.\n3. Only then re-encode. On two Arm cores one film takes most of a night.\n\nStep 2 alone should bring the disk under 60%.']]],
  ['A cron line for the first Monday', '3.2d', [['user', 'Cron line for 7 in the morning on the first Monday of the month?'], ['assistant', 'Cron cannot say that in one line, so let it run every Monday and check the date:\n\n```\n0 7 * * 1 [ "$(date +\\%d)" -le 7 ] && /path/to/script.sh\n```\n\nThe `\\%` matters: a bare % ends the command in a crontab.']]],
  ['A note for the neighbours', '9d', [['user', 'Write two friendly lines for the lift: water is off on Saturday from 10 to 1.'], ['assistant', 'The water will be off this Saturday from 10 to 1 while the tank is cleaned.\nFill a bucket before breakfast, and sorry for the trouble.']]]])
  .map(([title, ago, talk]) => ({ id: hex(16), title, t: back(ago), provider: 'openrouter', model: 'mistralai/mistral-small-3.2', cost: .0021, messages: talk.map(([role, content]) => ({ role, content })) }));
const ANSWERS = [[/disk|space|full|storage/i, 'Start with the largest folders:\n\n```\ndu -xh --max-depth=1 / | sort -h | tail\n```\n\nOld Docker images are the next place to look. **Containers, Clean up images** removes the ones nothing uses, and your apps keep running.'], [/back ?up|restore|copy/i, 'Two copies are worth more than one good one.\n\n1. Let PraxelOS make one every night under **Backups**.\n2. Send that folder to another machine once a week.\n3. Restore one of them on a quiet Sunday, so you know it works.'], [/./, 'Here is how I would go about it:\n\n1. Write down what should happen, in one sentence.\n2. Try it on something you can afford to lose.\n3. Look at the log before you change a second thing.\n\nThis answer is made up, because the demo has no model behind it. On your own server the one you chose replies here.']];
const plugins = readdirSync(join(ROOT, 'plugins')).map((id) => ({ ...JSON.parse(read(`plugins/${id}/plugin.json`)), wasm: '', installed: !EMPTY, built_in: true, path: '' })).map((p) => ({ ...p, folder: p.folder.replace('~', HOME), data: null }));
const PLACES = table('Saltmere||A made-up coast|21|-30\nLisbon||Portugal|38.72|-9.14\nMumbai|Maharashtra|India|19.07|72.88\nNairobi||Kenya|-1.29|36.82\nToronto|Ontario|Canada|43.65|-79.38\nLondon|England|United Kingdom|51.51|-.13\nBerlin||Germany|52.52|13.41\nNew York|New York|United States|40.71|-74.01\nTokyo||Japan|35.69|139.69\nSydney|New South Wales|Australia|-33.87|151.21').map(([name, admin1, country, latitude, longitude]) => ({ name, admin1, country, latitude: +latitude, longitude: +longitude }));
const NEWS = ['Ferry timetable changes on Monday, and the 6.40 is back', 'The bakery on Rose Street will sell bread by the half loaf', 'Council wants opinions on the new bus shelter', 'Two cranes, one bridge: what the closures mean for you', 'Fish market keeps its Saturday, moves its Sunday', 'Library fines are gone. The books are still wanted back', 'Why the clock tower was seven minutes fast all summer', 'Monsoon drains cleared early for the first time in years'];
const PREFS = env.DEMO_PREFS;
let rev = 1, wall = null, prefs = PREFS && existsSync(PREFS) ? JSON.parse(readFileSync(PREFS, 'utf8')) : used({
  owner: 'Meera', city: { name: 'Saltmere', lat: 21, lon: -30 }, feeds: ['https://harbour-post.example/feed.xml'], notes: 'Attic disk two clicks when it is cold. Copy it twice before replacing it.\n\nGate code changed, ask next door.',
  todo: [{ text: 'Label the spare disks', done: true }, { text: 'Renew the domain' }, { text: 'Print the harbour photos' }], snippets: [{ name: 'What takes the space here', text: 'du -sh * | sort -h', enter: true }, { name: 'Follow the cloud log', text: 'docker logs -f --tail 50 praxel-nextcloud-app-1', enter: true }],
  links: [{ id: 'link-letters', name: 'Family letters', url: 'https://letters.tidepool.example', icon: 'feather', colors: ['#FF9F0A', '#FF453A'] }, { id: 'link-tides', name: 'Tide tables', url: 'https://tides.tidepool.example', icon: 'chart-line', colors: ['#64D2FF', '#1D4ED8'] }, { id: 'link-post', name: 'Harbour Post', url: 'https://harbour-post.example', icon: 'newspaper', colors: ['#8E8E93', '#48484A'] }],
}, {});
if (prefs.wallpaper?.kind === 'image') delete prefs.wallpaper; // the picture itself was not kept

// ================================================================ The answers

const OK = { ok: true }, id = (list, v) => list.find((x) => x.id === v) || fail(404, 'That is gone'), drop = (list, f) => { const i = list.findIndex(f); if (i >= 0) list.splice(i, 1); return OK; };
let signedIn = !env.DEMO_LOGIN, setup = env.DEMO_LOGIN === 'setup', totp = false;
// ---- The people who may sign in ----
const folk = [{ id: 'owner', name: used('Meera', ''), face: used('drawn:owl', ''), role: 'owner', apps: [], created: back(used('212d', '41m')), seen: now(), devices: 2, totp: false, passkeys: 0, fresh: false, blocked: false },
  ...used([{ id: '5a1c0e77b2d4', name: 'Arun', face: 'drawn:fox', role: 'admin', apps: [], created: back('60d'), seen: back('3h'), devices: 1, totp: true, passkeys: 1, fresh: false, blocked: false }, { id: 'c81f4d20aa95', name: 'Noor', face: '', role: 'guest', apps: ['jellyfin', 'immich'], created: back('21d'), seen: back('26h'), devices: 1, totp: false, passkeys: 0, fresh: false, blocked: false },
    { id: '77be19f3c0d2', name: 'Grandpa', face: 'drawn:boat', role: 'guest', apps: ['jellyfin'], created: back('2d'), seen: 0, devices: 0, totp: false, passkeys: 0, fresh: true, blocked: false }])];
const portraits = new Map(), own = new Map(); let who = used({ admin: 1, guest: 2, fresh: 3 }[env.DEMO_WHO] || 0, 0), zone = 'Etc/UTC', planned = null, away = [0, 0], build = hex(12);
const mePublic = () => { const p = folk[who]; return { id: p.id, name: p.name, face: p.face, role: p.role, apps: p.apps, fresh: p.fresh, several: folk.length > 1 }; };
const person = (i) => folk.find((p) => p.id === i) || fail(404, 'That person is not here any more'), nameOk = (n, but) => { n = (n || '').trim().replace(/\s+/g, ' ').slice(0, 40); if (!n) fail(400, 'Give the person a name'); if (folk.some((p) => p !== but && p.name.toLowerCase() === n.toLowerCase())) fail(409, 'Somebody here has that name already'); return n; };
const strong = (p) => { if ((p || '').length < 12) fail(400, 'Use at least 12 characters'); };
/** What a guest may call. Everything else is for the owner and administrators. */
const GUEST = /^(GET (me|me\/picture|prefs|info|apps|metrics|weather|news|scenes|pictures|pictures\/\w+|icons|icons\/\w+\/\d+|auth|passkeys)|PUT (me|prefs|passkeys)|POST (me\/picture|pictures|auth\/\w+|auth\/totp\/\w+|passkeys)|DELETE (me\/picture|pictures\/\w+|auth\/sessions\/\w+|passkeys\/[\w-]+))$/;
const may = (line) => { const p = folk[who]; if (p.role === 'guest' && !GUEST.test(line)) fail(403, 'Only an administrator of this server can do that'); if (p.fresh && !/^(GET (me|me\/picture|prefs|info)|PUT me|POST (auth\/(password|logout)|me\/picture))$/.test(line)) fail(403, 'Choose your own password first'); };
/** Gone for a while, as a server that restarts: no answer at all, then a new start with its apps coming up one by one. */
function leave(action) {
  const t = Date.now(), long = (+env.DEMO_AWAY || 9) * 1000; away = [t + 2500, t + 2500 + (action === 'reboot' ? long : 60000)];
  setTimeout(() => { for (const b of boxes) b.state = 'exited'; BOOT = now() - 4; reboot = false; boxes.forEach((b, i) => setTimeout(() => { b.state = 'running'; }, 1200 * (i + 1))); }, away[1] - t - 200);
}
const renew = () => { const t = Date.now(); away = [t + 1200, t + 3200]; setTimeout(() => { build = hex(12); }, 2000); };
const devices = used([{ id: hex(8), name: 'Desk PC', created: back('20d') }]), passkeys = used([{ id: hex(8), name: 'Chrome on Android', host: 'os.tidepool.example', created: back('80d') }]), pictures = new Map(), saved = used([{ name: 'garden', created: back('9d') }]);
const sessions = [{ id: 'this', agent: EDGE, created: back('14m'), seen: now(), current: true }, ...used([{ id: 'phone', agent: PHONE, created: back('9h'), seen: back('41m'), current: false }])];

// ---- Work that takes a while, one line at a time ----
const jobs = [];
/** whole: a step that must not stop halfway, such as installing updates. */
function job(title, app, lines, done = () => {}, whole = false) {
  const j = { id: hex(12), title, app, status: 'running', started: now(), ended: null, lines: [], whole }; jobs.unshift(j);
  const step = () => { if (j.status !== 'running') return; const l = lines.shift(); if (l instanceof Error) { j.lines.push(` ${l.message}`, 'docker exited with code 1'); Object.assign(j, { status: 'failed', ended: now() }); } else if (l != null) { j.lines.push(...[l].flat()); setTimeout(step, 350 + Math.random() * 700); } else { done(); Object.assign(j, { status: 'done', ended: now() }); note('job', title); } };
  setTimeout(step, 250); return { job: j.id };
}
const brief = ({ lines, whole, ...j }) => ({ ...j, last: lines.at(-1) ?? null });
/** What docker compose says while it loads: every image and its layers. Lines in a list come together. An image called nosuch is not there. */
const pull = (yaml) => { const l = parts(yaml).map((p) => ({ n: p.name, bad: /nosuch/.test(p.image), layers: [1, 2, 3, 4].map(() => hex(12)) })), bad = l.find((p) => p.bad); return [l.flatMap((p) => [` ${p.n} Pulling`, ...(p.bad ? [] : p.layers.map((x) => ` ${x} Pulling fs layer`))]), ...(bad ? [new Error(`${bad.n} Error pull access denied, repository does not exist or may require 'docker login'`)] : l.flatMap((p) => [[` ${p.layers[0]} Pull complete`], [1, 2].map((i) => ` ${p.layers[i]} Pull complete`), [` ${p.layers[3]} Pull complete`, ` ${p.n} Pulled`]]))]; };
/** The two things the server asks docker for when an app comes, as in bring_up() in src/store.rs. */
const rise = (id, yaml) => { const at = `${DATA}/apps/${id}`, ask = (what) => `$ docker compose -p praxel-${id} --project-directory ${at} -f ${at}/compose.yaml --env-file ${at}/.env ${what}`, l = parts(yaml).map((p) => `praxel-${id}-${p.name}-1`); return [ask('pull --ignore-buildable'), ...pull(yaml), [ask('up -d --build --remove-orphans'), ` Network praxel-${id}_default  Created`, ...l.map((n) => ` Container ${n}  Creating`)], l.flatMap((n) => [` Container ${n}  Created`, ` Container ${n}  Starting`]), ...l.map((n) => ` Container ${n}  Started`)]; };
const appRow = (id) => { const a = apps.get(id), m = a.manifest; return { id, name: m.name, icon: m.icon, colors: m.colors, notes: m.notes, site: m.site, port: a.port, bind: a.bind, url: a.url, custom: a.custom, installed: a.installed, state: state(id), job: jobs.find((j) => j.app === id && j.status === 'running')?.id ?? null }; };
function appAct(id, { action, file }) {
  const a = apps.get(id) || fail(404, 'That app is not installed'), n = a.manifest.name, up = (s) => ofApp(id).forEach((b) => Object.assign(b, { state: s, since: now() })), each = (w) => ofApp(id).map((b) => ` Container ${b.name}  ${w}`);
  if (action === 'delete-backup') { copies.set(id, (copies.get(id) || []).filter((c) => c.file !== file)); return OK; }
  return ({ start: () => job(`Start ${n}`, id, each('Started'), () => bring(id)), stop: () => job(`Stop ${n}`, id, each('Stopped'), () => up('exited')), restart: () => job(`Restart ${n}`, id, each('Started'), () => up('running')),
    update: () => job(`Update ${n}`, id, [...pull(a.compose), ...each('Started')], () => bring(id)), backup: () => job(`Back up ${n}`, id, [...each('Stopped'), `Copying ${DATA}/apps/${id}`, ...each('Started')], () => keep('app', id, false)),
    restore: () => job(`Restore ${n}`, id, [...each('Stopped'), `Unpacking ${file}`, ...each('Started')], () => bring(id)), uninstall: () => job(`Uninstall ${n}`, id, each('Removed'), () => { clear(id); apps.delete(id); STORE.find((m) => m.id === id)?.id && gone.add(id); }), erase: () => job(`Uninstall ${n}`, id, [...each('Removed'), 'Deleting its data'], () => { clear(id); apps.delete(id); }) }[action] || (() => fail(400, 'Unknown action')))();
}
const gone = new Set();

// ---- Files, here and on another machine ----
const treeOf = (host) => (host ? trees[host] || fail(502, `ssh: connect to host ${id(hosts, host).host} port 22: Connection timed out`) : files);
const row = (p, f) => ({ name: posix.basename(p), path: p, dir: !!f.dir, link: false, size: f.size, mtime: f.mtime, mode: f.mode, owner: f.owner }), under = (t, p) => [...t.keys()].filter((k) => k === p || k.startsWith(`${p === '/' ? '' : p}/`));
const free = (t, dir, name) => { const [stem, ext] = /^(.+?)(\.[^.]+)?$/.exec(name).slice(1); let p = posix.join(dir, name); for (let n = 2; t.has(p); n++) p = posix.join(dir, `${stem} ${n}${ext || ''}`); return p; };
const shift = (t, from, to, copy) => { for (const k of under(t, from)) { const f = t.get(k); t.set(to + k.slice(from.length), { ...f }); if (!copy) t.delete(k); } };
const put = (t, p, f) => t.set(p, { size: 0, mtime: now(), mode: f.dir ? '755' : '644', owner: 'ubuntu', ...f });
function list(t, path) { const own = t === files ? HOME : '/home/meera', p = path ? posix.normalize(path.replace(/^~(?=\/|$)/, own)) : own, f = t.get(p) || fail(404, 'That folder does not exist'); if (!f.dir) fail(400, 'That is not a folder'); return { path: p, home: t === files ? HOME : '/home/meera', entries: [...t].filter(([k]) => k !== p && posix.dirname(k) === p).map(([k, x]) => row(k, x)) }; }
function fileOp(t, { op, paths = [], to = '', name = '' }) {
  const undo = [];
  if (op === 'mkdir' || op === 'touch') { const p = posix.join(to, name); if (t.has(p)) fail(409, `${name} already exists`); put(t, p, op === 'mkdir' ? { dir: true, size: 4096 } : { text: '' }); }
  else if (op === 'rename') { const p = posix.join(posix.dirname(paths[0]), name); if (t.has(p)) fail(409, `${name} already exists`); shift(t, paths[0], p); }
  else if (op === 'copy' || op === 'move') for (const p of paths) shift(t, p, free(t, to, posix.basename(p)), op === 'copy');
  else if (op === 'trash') for (const p of paths) { const k = hex(12); trash.unshift({ id: k, path: p, when: now(), name: posix.basename(p), dir: !!t.get(p)?.dir, size: t.get(p)?.size || 0, kept: under(t, p).map((x) => [x, t.get(x)]) }); under(t, p).forEach((x) => t.delete(x)); undo.push(k); }
  else if (op === 'restore') for (const k of paths) { const i = trash.findIndex((x) => x.id === k); if (i >= 0) trash.splice(i, 1)[0].kept.forEach(([x, f]) => t.set(x, f)); }
  else if (op === 'erase') for (const k of paths) drop(trash, (x) => x.id === k);
  else if (op === 'delete') for (const p of paths) under(t, p).forEach((x) => t.delete(x));
  else if (op === 'chmod') for (const p of paths) t.get(p).mode = name;
  else if (op === 'compress') put(t, free(t, posix.dirname(paths[0]), `${name}.tar.gz`), { size: 4e6 });
  else if (op === 'extract') put(t, free(t, posix.dirname(paths[0]), posix.basename(paths[0]).replace(/\.(tar\.\w+|tgz|tar|zip)$/, '')), { dir: true, size: 4096 });
  else fail(400, 'Unknown action');
  if (op !== 'restore') note(op, paths.join(', ') || posix.join(to, name)); return { ok: true, undo };
}
const find = (t, path, text) => { const l = [...t].filter(([k]) => k !== path && k.startsWith(path === '/' ? '/' : `${path}/`) && posix.basename(k).toLowerCase().includes(text.toLowerCase())).map(([k, f]) => row(k, f)); return { entries: l.slice(0, 200), more: l.length > 200 }; };
function text(t, p) { const f = t.get(p) || fail(404, 'That file does not exist'), w = wordsOf(p, f); if (w == null) fail(400, 'This is not a text file'); return { path: p, text: w, stamp: String(f.mtime) }; }
function raw(t, p) { const f = t.get(p) || fail(404, 'That file does not exist'), play = PLAYS[kind(p)], w = wordsOf(p, f); return f.data ? [f.type || 'application/octet-stream', f.data] : play?.[1] ? [play[0], play[1](p)] : ['text/plain; charset=utf-8', Buffer.from(w ?? 'This file has no contents in the demo.')]; }

// ---- The rest ----
const alerts = () => [...metrics().disks.filter((d) => d.pct >= limits.disk).map((d) => ({ level: 'warning', text: `Disk ${d.mount} is ${Math.round(d.pct)}% full`, open: 'monitor' })), ...services.filter((s) => s.active === 'failed').map((s) => ({ level: 'error', text: `${s.name} has failed`, open: 'services' })), ...(reboot ? [{ level: 'info', text: 'Restart the server to finish installing updates', open: 'updates' }] : []),
  ...certs.filter((c) => c.until - now() < 14 * DAY).map((c) => ({ level: 'warning', text: `The certificate of ${c.host} ends in ${Math.floor((c.until - now()) / DAY)} days`, open: 'domains' })), ...hosts.filter((h) => h.id === 'greenhouse').map((h) => ({ level: 'error', text: `${h.name} is not answering`, open: 'servers' }))];
function weather({ q, lat, lon }) {
  if (q) return { results: PLACES.filter((p) => p.name.toLowerCase().startsWith(q.toLowerCase())) };
  const s = seed(`${lat}${lon}`), warm = 31 - Math.abs(lat) * .42, day = (i) => new Date(Date.now() + i * 864e5).toLocaleDateString('sv'), h = new Date().getHours(), codes = [2, 61, 80, 1, 3];
  return { current: { time: `${day(0)}T${String(h).padStart(2, '0')}:00`, temperature_2m: tenth(warm - 2), apparent_temperature: tenth(warm + 2.4), weather_code: codes[0], wind_speed_10m: 11.2, is_day: h > 5 && h < 19 ? 1 : 0 }, daily: { time: [0, 1, 2, 3, 4].map(day), weather_code: codes, temperature_2m_max: [0, 1, 2, 3, 4].map((i) => tenth(warm + roll(s + i) * 3)), temperature_2m_min: [0, 1, 2, 3, 4].map((i) => tenth(warm - 7 + roll(s + i, 1) * 2)) } };
}
const places = () => [...copies].filter(([, c]) => c.length).map(([place, c]) => ({ place, copies: c })), databases = () => boxes.filter((b) => /postgres|mariadb|mysql/.test(b.image)).map((b) => ({ name: b.name, engine: /postgres/.test(b.image) ? 'postgres' : 'mysql', running: b.state === 'running' }));
const listening = () => [...table(`22|tcp||sshd // 53|udp|1|systemd-resolve // 7700|tcp|1|praxel-os${used(' // 41641|udp||tailscaled')}`).map(([port, proto, local, by]) => ({ port: +port, proto, local: !!local, by })), ...boxes.filter((b) => b.port && b.state === 'running').map((b) => ({ port: b.port, proto: 'tcp', local: b.ports.startsWith('127.'), by: 'docker-proxy' }))].sort((a, b) => a.port - b.port);
function deploy(p, { action, tag }) {
  if (action === 'staging') { const t = `v${Math.max(0, ...p.versions.map((v) => +v.tag.slice(1))) + 1}`; return job(`Build ${p.name} for staging`, `_project-${p.id}`, ['Cloning into \'src\'...', '8c21e0f Round the jetty time to the minute', '#1 [internal] load build definition from Dockerfile', '#5 [3/3] COPY . .', `Waiting for an answer on port ${p.staging_port}`, 'It answers (code 200).'], () => { p.versions.unshift({ tag: t, commit: '8c21e0f Round the jetty time to the minute', when: now() }); p.staging = t; }); }
  if (action === 'remove') return job(`Remove ${p.name}`, `_project-${p.id}`, ['Removing its containers'], () => drop(projects, (x) => x === p));
  const to = action === 'release' ? p.staging : tag; return job(`${action === 'release' ? 'Release' : 'Go back to an earlier'} ${p.name}`, `_project-${p.id}`, [`Waiting for an answer on port ${p.live_port}`, 'It answers (code 200).'], () => { p.live = to; });
}
const manifestOf = (id_) => plugins.find((p) => p.id === id_) || fail(404, 'That add-on is not installed');

/** "GET files/text": what to answer. A star matches one part of the address. p: those parts, q: the query, b: the body. */
const API = {
  'GET public': () => ({ setup, inside: signedIn, passkey: false, several: folk.length > 1, ...Object.fromEntries(['name', 'theme', 'paint', 'accent', 'os', 'clock24', 'wallpaper'].map((k) => [k, prefs[k]])) }), 'GET health': () => ({ status: 'ok', version: INFO.version }),
  'POST auth/setup/check': ({ b }) => { if (b.code !== 'demo') fail(403, 'That setup code is not right. Here it is the word demo'); return OK; },
  'POST auth/setup': ({ b }) => { if (b.code !== 'demo') fail(403, 'That setup code is not right. Here it is the word demo'); strong(b.password); Object.assign(folk[0], { name: (b.name || '').trim(), face: b.face || '' }); setup = false; signedIn = true; who = 0; return OK; },
  'POST auth/login': ({ b }) => { const t = (b.who || '').trim().toLowerCase(), i = t ? folk.findIndex((p) => p.id === t || p.name.toLowerCase() === t) : 0; if (i < 0 || (b.password || '').length < 12 || b.password.startsWith('wrong')) fail(401, t ? 'Incorrect name, password or code' : 'Incorrect password or code'); if (folk[i].blocked) fail(403, 'This account is locked. Ask whoever looks after this server'); if (folk[i].totp) { if (!b.code) return { ok: false, code_required: true }; if (!/^\d{6}$/.test(b.code) || b.code === '000000') fail(401, 'Incorrect name, password or code'); } who = i; signedIn = true; folk[i].seen = now(); return OK; }, 'POST auth/logout': () => { signedIn = false; return OK; },
  'GET auth': () => ({ totp, sessions }), 'POST auth/password': ({ b }) => { strong(b.password); folk[who].fresh = false; return OK; }, 'DELETE auth/sessions/*': ({ p }) => drop(sessions, (s) => s.id === p[0]), 'POST auth/totp': () => ({ secret: 'DEMODEMODEMODEMODEMODEMODEMODEMO', uri: 'otpauth://totp/PraxelOS:demo?secret=DEMODEMODEMODEMO&issuer=PraxelOS' }), 'POST auth/totp/enable': () => { totp = true; return OK; }, 'POST auth/totp/disable': () => { totp = false; return OK; },
  'GET passkeys': () => passkeys, 'DELETE passkeys/*': ({ p }) => drop(passkeys, (k) => k.id === p[0]), 'GET devices': () => devices, 'POST devices': ({ b }) => { devices.push({ id: hex(8), name: b.name, created: now() }); return { token: 'demo-key-that-opens-nothing' }; }, 'DELETE devices/*': ({ p }) => drop(devices, (k) => k.id === p[0]),
  'GET me': mePublic, 'PUT me': ({ b }) => { const p = folk[who]; if (b.name !== undefined) p.name = p.role === 'owner' && !b.name.trim() ? '' : nameOk(b.name, p); if (b.face !== undefined) { if (!/^$|^drawn:\w+$/.test(b.face)) fail(400, 'There is no such picture'); p.face = b.face; } return mePublic(); },
  'GET me/picture': () => portraits.get(folk[who].id) || fail(404, 'There is no picture'), 'POST me/picture': ({ raw: d, type }) => { const p = folk[who]; portraits.set(p.id, [type || 'image/jpeg', d]); p.face = `own:${hex(8, d)}`; return mePublic(); }, 'DELETE me/picture': () => { const p = folk[who]; portraits.delete(p.id); p.face = ''; return mePublic(); },
  'GET people': () => ({ people: folk, me: folk[who].id }), 'GET people/*/picture': ({ p }) => portraits.get(p[0]) || fail(404, 'There is no picture'),
  'POST people': ({ b }) => { const name = nameOk(b.name); strong(b.password); const role = b.role === 'admin' ? 'admin' : 'guest'; if (role === 'admin' && folk[who].role !== 'owner') fail(403, 'Only the owner can make someone an administrator'); const p = { id: hex(12), name, face: b.face || '', role, apps: role === 'guest' ? b.apps || [] : [], created: now(), seen: 0, devices: 0, totp: false, passkeys: 0, fresh: true, blocked: false }; folk.push(p); note('person-add', name); return p; },
  'POST people/*': ({ p: [i], b }) => { const p = person(i); if (p.role === 'owner') fail(403, 'Nobody else can change the owner'); if ((p.role === 'admin' || b.role === 'admin') && folk[who].role !== 'owner') fail(403, 'Only the owner can change an administrator'); if (b.name !== undefined) p.name = nameOk(b.name, p); if (b.role) p.role = b.role; if (b.apps) p.apps = b.apps; if (p.role === 'admin') p.apps = []; if (b.blocked !== undefined) { p.blocked = !!b.blocked; if (p.blocked) p.devices = 0; } if (b.password) { strong(b.password); p.fresh = true; p.devices = 0; } note('person-change', p.name); return p; },
  'DELETE people/*': ({ p: [i] }) => { const p = person(i); if (p.role === 'owner') fail(403, 'The owner cannot be removed'); if (p === folk[who]) fail(409, 'Somebody else has to remove you'); folk.splice(folk.indexOf(p), 1); who = Math.min(who, folk.length - 1); return note('person-remove', p.name); },
  'GET machine': () => ({ hostname: INFO.hostname, zone, now: now(), synced: true, can: { name: true, zone: true, power: true }, planned }),
  'POST machine': ({ b }) => { if (b.hostname !== undefined) { if (!/^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?$/i.test(b.hostname)) fail(400, 'Use letters, numbers and hyphens, up to 63'); INFO.hostname = b.hostname; note('hostname', b.hostname); } if (b.zone !== undefined) { if (!/^[A-Z][\w+-]*(\/[\w+-]+){0,2}$/i.test(b.zone)) fail(400, 'There is no such time zone'); zone = b.zone; note('zone', b.zone); } return API['GET machine'](); },
  'GET prefs': () => (who ? { ...(own.get(folk[who].id) || {}), rev } : { ...prefs, rev }), 'PUT prefs': ({ b: { rev: from, ...b } }) => { if (who) { own.set(folk[who].id, b); return { ok: true, rev: ++rev }; } if (from !== undefined && from !== rev) fail(409, 'Another device changed the settings in the meantime'); prefs = b; rev++; if (PREFS) writeFileSync(PREFS, JSON.stringify(prefs)); return { ok: true, rev }; },
  'GET info': () => (folk[who].role === 'guest' ? { version: INFO.version, installer: INFO.installer, hostname: INFO.hostname, guest: true } : INFO), 'GET steps': () => ({ lock: totp, copies: plans.length > 0, app: apps.size > 0, key: KEY }), 'GET metrics': () => { const m = metrics(); return folk[who].role === 'guest' ? { rev: m.rev, version: m.version } : m; }, 'GET metrics/*': ({ p }) => history(p[0]), 'GET processes': processes, 'POST processes': ({ b }) => { killed.add(b.pid); return OK; }, 'GET alerts': alerts, 'GET activity': () => activity,
  'GET check': ({ q }) => ({ up: true, code: 200, ms: 40 + seed(q.url) % 240 }), 'GET services': () => services, 'POST services': ({ b }) => { const s = services.find((x) => x.name === b.name), [active, sub] = b.action === 'stop' ? ['inactive', 'dead'] : ['start', 'restart'].includes(b.action) ? ['active', 'running'] : [s.active, s.sub]; Object.assign(s, { active, sub, boot: { enable: 'enabled', disable: 'disabled' }[b.action] || s.boot }); return note(`service-${b.action}`, b.name); },
  'GET logs': ({ q }) => ({ text: journal(q.unit, !!q.errors) }), 'GET updates': () => ({ checked: true, packages, reboot }), 'POST updates': ({ b }) => (b.action === 'refresh' ? job('Check for updates', 'system-updates', ['Hit:1 http://ports.ubuntu.com noble InRelease', 'Reading package lists...'], undefined, true) : job('Install updates', 'system-updates', packages.flatMap((p) => [`Unpacking ${p.name} (${p.to}) over (${p.from}) ...`, `Setting up ${p.name} (${p.to}) ...`]), () => { packages = []; reboot = true; }, true)), 'POST power': ({ b }) => { const j = jobs.find((x) => x.status === 'running'); if (j) fail(409, `Still busy: ${j.title}. Wait until it is finished, or cancel it in Activity`); if (b.action === 'cancel') { planned = null; return note('power', 'Planned restart cancelled'); } if (b.in) { planned = { action: b.action, at: now() + b.in * 60 }; return note('power', `${b.action} in ${b.in} minutes`); } leave(b.action); return note('power', b.action); },
  'GET network': () => ({ firewall: 'iptables', ports_error: null, rules_error: null, ports: listening(), rules }), 'POST network': ({ b }) => { if (!b.open && b.port === 22) fail(409, 'Port 22 is how you reach this server over SSH, so it stays open'); drop(rules, (r) => +r.port === b.port && r.proto === b.proto); if (b.open) rules.push({ port: String(b.port), proto: b.proto, mine: true }); return note(b.open ? 'port-open' : 'port-close', `${b.port}/${b.proto}`); },
  'GET cron': () => ({ text: cron }), 'PUT cron': ({ b }) => { cron = b.text; return note('cron', 'Scheduled tasks changed'); },
  'GET files': ({ q }) => list(files, q.path), 'POST files': ({ b }) => fileOp(files, b), 'GET files/search': ({ q }) => find(files, q.path || HOME, q.q), 'GET files/text': ({ q }) => text(files, q.path), 'PUT files/text': ({ b }) => { put(files, b.path, { ...files.get(b.path), text: b.text, size: Buffer.byteLength(b.text), mtime: now() }); return { stamp: String(now()) }; }, 'GET files/trash': () => trash.map(({ kept, ...x }) => x),
  'GET files/raw': ({ q }) => raw(files, q.path), 'POST files/upload': ({ q, raw: d, type }) => { put(files, q.path, { data: d, size: d.length, type }); return note('upload', q.path); },
  'GET jobs': () => jobs.slice(0, 30).map(brief), 'GET jobs/*': ({ p, q }) => { const j = id(jobs, p[0]), n = +q.from || 0; return { ...brief(j), lines: j.lines.slice(n), next: j.lines.length }; }, 'DELETE jobs/*': ({ p }) => { const j = id(jobs, p[0]); if (j.status !== 'running') return OK; j.lines.push(j.whole ? 'This step cannot stop halfway, so it runs to its end' : 'Cancelled'); if (!j.whole) Object.assign(j, { status: 'cancelled', ended: now() }); return OK; },
  'GET containers': () => boxes.map((b) => ({ id: b.id, name: b.name, image: b.image, state: b.state, status: `${{ running: 'Up', exited: 'Exited (0)', restarting: 'Restarting (1)', paused: 'Up' }[b.state]} ${b.state === 'exited' ? `${Math.max(1, Math.round((now() - b.since) / DAY))} days ago` : b.state === 'restarting' ? '12 seconds ago' : `${Math.max(1, Math.round((now() - b.since) / DAY))} days`}${b.health ? ` (${b.health})` : ''}`, ports: b.ports, project: b.project })),
  'POST containers': ({ b }) => { const c = boxes.find((x) => x.name === b.name) || fail(404, 'That container is gone'); if (b.action === 'remove') drop(boxes, (x) => x === c); else Object.assign(c, { state: { stop: 'exited', pause: 'paused' }[b.action] || 'running', since: now() }); return note(`container-${b.action}`, b.name); },
  'GET containers/stats': () => boxes.filter((b) => b.state === 'running').map((b) => { const s = seed(b.name), c = drift(now(), 9, s) * (1 + (s % 5)); return { name: b.name, cpu: `${c.toFixed(2)}%`, mem: `${20 + (s % 380)}MiB / 11.64GiB`, net: `${(s % 90) / 10}GB / ${(s % 70) / 10}GB` }; }), 'GET containers/*/logs': ({ p }) => ({ text: Array.from({ length: 60 }, (_, i) => `${new Date((now() - (60 - i) * 97) * 1000).toISOString()} ${['GET / 200 12ms', 'ready to accept connections', 'checkpoint complete: wrote 41 buffers', 'job queue is empty', 'GET /health 200 1ms'][seed(p[0] + i) % 5]}`).join('\n') }),
  'GET images': () => [...new Set(boxes.map((b) => b.image))].map((i) => { const s = seed(i), [name, tag = 'latest'] = i.split(/:(?=[^/]+$)/); return { id: hex(12, i), name, tag, size: `${60 + (s % 900)}MB`, age: `${2 + (s % 9)} weeks ago` }; }), 'DELETE images': () => job('Clean up images', null, ['Deleted Images:', 'untagged: portainer/portainer-ce:2.19.4', 'Total reclaimed space: 412.6MB']),
  'GET store': () => STORE.map((m) => ({ ...m, fits: m.arch.includes('aarch64'), installed: apps.has(m.id), kept: gone.has(m.id) && !apps.has(m.id) })), 'GET apps': () => ({ apps: [...apps.keys()].map(appRow).filter((a) => folk[who].role !== 'guest' || folk[who].apps.includes(a.id)).sort((a, b) => a.name.localeCompare(b.name)), error: null }),
  'POST apps': ({ b }) => { const m = STORE.find((x) => x.id === b.id) || fail(404, 'That app is not in the store'); if (apps.has(m.id)) fail(409, `${m.name} is already installed`); add(m, b); return job(`Install ${m.name}`, m.id, rise(m.id, YAML[m.id]), () => bring(m.id)); },
  'PUT apps/custom': ({ b }) => { const k = b.name.toLowerCase().replace(/[^a-z0-9]+/g, '-'); add({ id: k, name: b.name, icon: b.icon, colors: b.colors, notes: '', site: '', port: b.port, fields: [] }, { compose: b.compose, custom: true, port: b.port, url: b.url }); return { ...job(`Install ${b.name}`, k, rise(k, b.compose), () => bring(k)), id: k }; },
  'GET apps/*': ({ p }) => { const a = apps.get(p[0]) || fail(404, 'That app is not installed'); return { app: { manifest: a.manifest, port: a.port, bind: a.bind, url: a.url, installed: a.installed, custom: a.custom, kept: false }, backups: copies.get(p[0]) || [], compose: a.compose, env: a.env }; }, 'PUT apps/*': ({ p, b }) => { Object.assign(apps.get(p[0]), b); return job(`Apply settings of ${apps.get(p[0]).manifest.name}`, p[0], [' Container  Recreated', ' Container  Started'], () => bring(p[0])); }, 'POST apps/*': ({ p, b }) => appAct(p[0], b), 'GET apps/*/logs': ({ p }) => API['GET containers/*/logs']({ p }),
  'GET hosts': () => ({ hosts, key: sshKey }), 'POST hosts': ({ b }) => { if (b.test) return { system: 'Linux 6.12.44 aarch64' }; const h = { id: hex(6), name: b.name, user: b.user, host: b.host, port: b.port || 22, auth: b.password ? 'password' : b.key ? 'key' : '' }; hosts.push(h); return h; }, 'POST hosts/key': () => ({ key: sshKey ||= `ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI${hex(32)} praxelos` }), 'DELETE hosts/*': ({ p }) => drop(hosts, (h) => h.id === p[0]), 'GET hosts/*': ({ p }) => { const h = id(hosts, p[0]); treeOf(h.id); return probe(h); }, 'GET fleet': fleet,
  'GET hosts/*/detail': ({ p }) => { treeOf(p[0]); return { processes: table('1204|root|6.1|1.2|smbd // 880|meera|3.4|11.6|ollama // 1431|root|1.0|2.2|tailscaled // 611|root|.3|.8|systemd-journal // 1|root|.1|.4|systemd'), services: table('ssh.service|active|running // smbd.service|active|running // ollama.service|active|running // tailscaled.service|active|running // cron.service|active|running // smartd.service|inactive|dead') }; }, 'POST hosts/*/detail': () => OK,
  'GET hosts/*/files': ({ p, q }) => list(treeOf(p[0]), q.path), 'POST hosts/*/files': ({ p, b }) => fileOp(treeOf(p[0]), b), 'GET hosts/*/files/search': ({ p, q }) => find(treeOf(p[0]), q.path, q.q), 'GET hosts/*/files/text': ({ p, q }) => text(treeOf(p[0]), q.path), 'GET hosts/*/files/raw': ({ p, q }) => raw(treeOf(p[0]), q.path),
  'GET terminals': () => [...terms.values()].map(({ id: i, title, created }) => ({ id: i, title, created })), 'POST terminals': ({ b }) => open(b), 'DELETE terminals/*': ({ p }) => { terms.get(p[0])?.end(); return OK; }, 'GET terminals/saved': ({ q }) => (q.host ? [] : saved),
  'GET messages': () => ({ inbox, channels, limits }), 'POST messages': ({ b }) => { channels.push({ id: hex(12), kind: b.kind, to: b.to, server: b.server || '', user: b.user || '' }); return OK; }, 'PUT messages': ({ b }) => { Object.assign(limits, b); return OK; }, 'DELETE messages': () => { inbox.length = 0; return OK; }, 'DELETE messages/*': ({ p }) => drop(channels, (c) => c.id === p[0]),
  'GET backups': () => ({ plans, databases: databases(), places: places() }), 'PUT backups': ({ b }) => { if (plans.some((x) => x.kind === b.kind && x.target === (b.target || ''))) fail(409, 'That already has a schedule. Remove the old one first'); plans.push({ id: hex(12), last: 0, ...b, target: b.target || '' }); return OK; }, 'DELETE backups/*': ({ p }) => drop(plans, (x) => x.id === p[0]),
  'POST backups': ({ b }) => { const n = { app: () => apps.get(b.target)?.manifest.name, database: () => `database ${b.target}`, folder: () => b.target, settings: () => 'PraxelOS settings' }[b.kind](), place = placeOf(b.kind, b.target || ''); if (b.action === 'delete') { copies.set(place, copies.get(place).filter((c) => c.file !== b.file)); return OK; } return b.action === 'backup' ? job(`Back up ${n}`, b.kind === 'app' ? b.target : place, ['Copying', 'Checking the copy'], () => keep(b.kind, b.target || '', false)) : job(`Restore ${n}`, place, [`Reading ${b.file}`, 'Done']); },
  'GET users': () => people, 'POST users': ({ b }) => { const u = people.find((x) => x.name === b.name); if (b.action === 'add') people.push({ name: b.name, id: 1010 + people.length, admin: false, me: false, home: `/home/${b.name}`, blocked: false, password: false }); else if (b.action === 'remove') drop(people, (x) => x === u); else Object.assign(u, { admin: { admin: true, 'not-admin': false }[b.action] ?? u.admin, blocked: { block: true, unblock: false }[b.action] ?? u.blocked }); return note(`user-${b.action}`, b.name); },
  'GET keys': () => ({ user: 'ubuntu', keys }), 'POST keys': ({ b }) => { if (b.remove) return drop(keys, (k) => k.print === b.remove); const [k, , n] = b.add.trim().split(/\s+/); if (!/^(ssh|ecdsa)/.test(k)) fail(400, 'That is not a public key. It starts with ssh-ed25519 or ssh-rsa'); keys.push({ print: `SHA256:${hex(43, b.add)}`, name: n || 'No name', kind: k }); return OK; },
  'GET domains': () => ({ ready: zones.length > 0, zones, certs }), 'POST domains': ({ b }) => { zones = b.token ? [{ id: hex(32, 'z1'), name: 'tidepool.example', status: 'active' }] : []; return OK; }, 'GET domains/*': ({ p }) => records[p[0]] || [], 'POST domains/*': ({ p, b }) => { const l = records[p[0]] ||= [], r = l.find((x) => x.id === b.id), v = { type: b.type, name: b.name, content: b.content, proxied: b.proxied, ttl: 1 }; if (r) Object.assign(r, v); else l.push({ id: hex(32), ...v }); return OK; }, 'DELETE domains/*/*': ({ p }) => drop(records[p[0]], (r) => r.id === p[1]),
  'POST certs': ({ b }) => { const h = b.host.replace(/^https?:\/\/|\/.*$/g, ''); certs.push(cert(h, 40 + seed(h) % 40)); return OK; }, 'DELETE certs': ({ q }) => drop(certs, (c) => c.host === q.host),
  'GET projects': () => projects.map(project), 'POST projects': ({ b }) => { const p = projects.find((x) => x.id === b.id) || (projects.push({ id: `${b.name}-${hex(4)}`, versions: [], live: '', staging: '', env: '' }), projects.at(-1)); const { id: _, ...v } = b; return Object.assign(p, v); }, 'GET projects/*': ({ p }) => { const x = id(projects, p[0]); return { project: project(x), env: x.env }; }, 'POST projects/*': ({ p, b }) => deploy(id(projects, p[0]), b),
  'GET ai': () => ({ providers, spent, chats: chats.map((c) => ({ id: c.id, title: c.title, t: c.t })) }), 'POST ai': ({ b }) => { const { key, ...v } = b, p = providers.find((x) => x.id === b.id); if (p) Object.assign(p, v); else providers.push({ ...v, id: hex(6) }); return p || providers.at(-1); }, 'PUT ai': ({ b }) => { spent.budget = b.budget; return OK; }, 'GET ai/providers/*': ({ p }) => (p[0] === 'attic' ? ['gemma3:4b', 'qwen3:4b'] : ['anthropic/claude-sonnet-5.6', 'mistralai/mistral-small-3.2', 'qwen/qwen3-32b']), 'DELETE ai/providers/*': ({ p }) => drop(providers, (x) => x.id === p[0]), 'GET ai/chats/*': ({ p }) => id(chats, p[0]), 'DELETE ai/chats/*': ({ p }) => drop(chats, (x) => x.id === p[0]),
  'GET plugins': () => plugins.map(({ data, ...p }) => p), 'POST plugins': ({ b }) => { const p = b.id ? manifestOf(b.id) : fail(400, 'The demo has no folder with an add-on in it'); Object.assign(p, { installed: true, folder: b.folder || p.folder }); return p; }, 'POST plugins/*': ({ p }) => ({ src: `/p/${manifestOf(p[0]).id}/index.html` }), 'DELETE plugins/*': ({ p }) => { manifestOf(p[0]).installed = false; return OK; },
  'GET weather': ({ q }) => weather(q), 'GET news': () => ({ name: 'Harbour Post', items: NEWS.map((title, i) => ({ title, link: `https://harbour-post.example/${i + 1}` })) }), 'GET spend': () => spent,
  'GET icons': () => ({ sets: [...kits.values()].sort((a, b) => a.own - b.own || a.when - b.when), most: 400 << 20 }), 'POST icons': async ({ q, raw: d }) => {
    const old = q.own && [...kits.values()].find((k) => k.own), key = old?.id || hex(12), up = join(KITS, 'up'); mkdirSync(KITS, { recursive: true }); writeFileSync(up, d);
    const r = JSON.parse(await reader([q.own ? 'own' : 'add', up, join(KITS, key), q.name || ''])); if (r.about.count === 1 && !q.own) { rmSync(join(KITS, key), { recursive: true }); return API['POST icons']({ q: { ...q, own: '1' }, raw: d }); }
    const set = { ...r.about, id: key }; kits.set(key, set); note('icons-add', set.name); return { set, from: r.from };
  }, 'POST icons/*': async ({ p, b }) => JSON.parse(await reader(['dress', kitAt(p[0]), b.style || ''], JSON.stringify({ want: b.want || [], pick: b.pick || [] }))), 'DELETE icons/*': ({ p }) => { rmSync(kitAt(p[0]), { recursive: true }); note('icons-remove', kits.get(p[0]).name); kits.delete(p[0]); return OK; },
  'GET icons/*/find': async ({ p, q }) => JSON.parse(await reader(['find', kitAt(p[0]), q.q || '', q.style || '', q.from || '0', q.n || '60'])), 'GET icons/*/*': async ({ p }) => { const d = await reader(['get', kitAt(p[0]), p[1]]); return [d[0] === 60 ? 'image/svg+xml' : d[0] === 0x89 ? 'image/png' : d[0] === 0xff ? 'image/jpeg' : 'image/webp', d]; },
  'GET scenes': () => scenes, 'GET pictures': () => [...pictures].map(([k, v]) => ({ id: k, size: v.data.length, when: v.when })), 'POST pictures': ({ raw: d, type }) => { const k = hex(12, d); pictures.set(k, { data: d, type, when: now() }); return { id: k }; }, 'GET pictures/*': ({ p }) => { const v = pictures.get(p[0]) || fail(404, 'That picture is gone'); return [v.type, v.data]; }, 'DELETE pictures/*': ({ p }) => { pictures.delete(p[0]); return OK; }, 'GET photo': () => ['image/svg+xml', picture('Hills from the bus.jpg')],
};
const PATHS = Object.keys(API).map((k) => { const [m, p] = k.split(' '); return [m, new RegExp(`^${p.replace(/\*/g, '([^/]+)')}$`), API[k], p.split('*').length]; }).sort((a, b) => a[3] - b[3]);

// ---- Wallpapers ----
// Icon packs you add are read by the real program and kept until the demo starts again.
const KITS = join(tmpdir(), 'praxel-demo-icons'), kits = new Map(), kitAt = (k) => (kits.has(k) ? join(KITS, k) : fail(404, 'That icon pack is gone')); rmSync(KITS, { recursive: true, force: true });
const reader = (args, input) => new Promise((ok, no) => { if (!env.PRAXEL_ICONS) return no(Object.assign(new Error('Start the demo with PRAXEL_ICONS to add icons'), { status: 501 })); const c = execFile(env.PRAXEL_ICONS, args, { maxBuffer: 1e8, encoding: 'buffer' }, (e, out, why) => (e ? no(Object.assign(new Error(String(why).trim() || 'That file could not be read'), { status: 400 })) : ok(out))); c.stdin.on('error', () => {}); c.stdin.end(input || ''); }); // it may finish without reading what it was given
const scenes = [...read('art/src/lib.rs').matchAll(/Scene \{\s*id: "(\w+)",\s*name: "([^"]+)",\s*about: "([^"]+)"/g)].map(([, i, name, about]) => ({ id: i, name, about })), DRAWN = join(tmpdir(), 'praxel-demo-scenes'); let drawing = Promise.resolve();
async function scene(name, q) {
  if (!scenes.some((s) => s.id === name)) fail(404, 'There is no such scene');
  const n = (v, or, lo, hi) => clamp(Math.round(+v) || or, lo, hi), a = [name, ['dawn', 'day', 'dusk', 'night'].includes(q.hour) ? q.hour : 'day', n(q.seed, 1, 1, 9999), n(q.w, 1600, 64, 3200), n(q.h, 1000, 64, 3200)], out = join(DRAWN, `${a.join('-')}.png`);
  if (!env.PRAXEL_ART) return ['image/svg+xml', Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" width="${a[3]}" height="${a[4]}"><path fill="#7E9FA6" d="M0 0h9999v9999H0z"/></svg>`)];
  mkdirSync(DRAWN, { recursive: true }); drawing = drawing.then(() => existsSync(out) || new Promise((done, no) => { execFile(env.PRAXEL_ART, [...a.map(String), out], (e) => (e ? no(e) : done())); })).catch(() => {}); await drawing;
  return existsSync(out) ? ['image/png', readFileSync(out)] : fail(500, 'The wallpaper could not be drawn');
}

// ---- A shell that knows a few words ----
const terms = new Map();
const SHELL = { help: () => 'This is a pretend shell. Try: ls, pwd, uptime, df -h, free -h, docker ps, uname -a, date, clear, exit', pwd: () => HOME, whoami: () => 'ubuntu', date: () => new Date().toString().slice(0, 24), hostname: () => NAME, ls: () => list(files, HOME).entries.filter((e) => e.name[0] !== '.').map((e) => (e.dir ? `\x1b[34m${e.name}\x1b[0m` : e.name)).join('  '), 'uname -a': () => `Linux ${NAME} ${INFO.kernel} #18~24.04.1-Ubuntu SMP aarch64 GNU/Linux`,
  uptime: () => { const m = metrics(); return ` ${new Date().toTimeString().slice(0, 8)} up ${Math.floor(m.uptime / DAY)} days,  1 user,  load average: ${m.load.map((l) => l.toFixed(2)).join(', ')}`; }, 'df -h': () => ['Filesystem      Size  Used Avail Use% Mounted on', ...metrics().disks.map((d) => `${d.device.padEnd(14)} ${[d.total, d.used, d.free].map((v) => `${(v / GB).toFixed(0)}G`.padStart(5)).join(' ')} ${`${Math.round(d.pct)}%`.padStart(4)} ${d.mount}`)].join('\n'),
  'free -h': () => { const m = metrics().mem, g = (v) => `${(v / GB).toFixed(1)}Gi`.padStart(11); return `               total        used        free\nMem:   ${g(m.total)} ${g(m.used)} ${g(m.total - m.used)}`; }, 'docker ps': () => ['CONTAINER ID   IMAGE                              NAMES', ...boxes.filter((b) => b.state === 'running').map((b) => `${b.id}   ${b.image.slice(0, 32).padEnd(34)} ${b.name}`)].join('\n') };
function open({ host, container, keep: name, cwd }) {
  const h = host && id(hosts, host); if (h) treeOf(h.id);
  const who = container ? `\x1b[0m/ # ` : `\x1b[32m${h ? `${h.user}@${h.name.toLowerCase()}` : `ubuntu@${NAME}`}\x1b[0m:\x1b[34m${!cwd || cwd === HOME ? '~' : cwd}\x1b[0m$ `, t = { id: hex(16), title: h?.name || container || name || 'This server', created: now(), past: '', line: '', viewers: new Set() }; terms.set(t.id, t);
  const say = (s) => { s = s.replace(/(?<!\r)\n/g, '\r\n'); t.past = (t.past + s).slice(-60000); t.viewers.forEach((v) => v(2, Buffer.from(s))); };
  t.end = () => { t.viewers.forEach((v) => { v(1, Buffer.from('{"ended":true}')); v(8, Buffer.alloc(0)); }); terms.delete(t.id); };
  t.keys = (d) => { for (const c of d) {
    if (c === '\r') { const w = t.line.trim(), done = SHELL[w] || SHELL[w.split(' ')[0]]; t.line = ''; if (w === 'exit') { say('\nlogout\n'); return t.end(); } if (/^curl .+bash$/.test(w)) renew(); say(w === 'clear' ? '\x1b[2J\x1b[H' : `\n${!w ? '' : done ? `${done()}\n` : /^(du|docker logs|curl|git|npm|top|htop|sudo|cat|cd)/.test(w) ? '' : `${w.split(' ')[0]}: command not found. This is a demo, try help\n`}`); say(who); }
    else if (c === '\x7f') { if (t.line) { t.line = t.line.slice(0, -1); say('\b \b'); } } else if (c === '\x03') { t.line = ''; say(`^C\n${who}`); } else if (c >= ' ') { t.line += c; say(c); }
  } };
  say(`Welcome to ${INFO.os} (GNU/Linux ${INFO.kernel} aarch64)\n\nThis is the demo: nothing you type reaches a real computer.\n\n${who}`); return { id: t.id };
}
/** Just enough of the WebSocket rules for one terminal. */
function socket(req, sock) {
  const t = terms.get(/^\/api\/terminals\/(\w+)\/ws$/.exec(req.url)?.[1]); if (!t || !signedIn) return sock.end('HTTP/1.1 404 Not Found\r\n\r\n');
  sock.write(`HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${createHash('sha1').update(`${req.headers['sec-websocket-key']}258EAFA5-E914-47DA-95CA-C5AB0DC85B11`).digest('base64')}\r\n\r\n`);
  const send = (op, d) => { const n = d.length, head = n < 126 ? Buffer.from([128 | op, n]) : n < 65536 ? Buffer.from([128 | op, 126, n >> 8, n & 255]) : Buffer.from([128 | op, 127, 0, 0, 0, 0, n >>> 24, (n >> 16) & 255, (n >> 8) & 255, n & 255]); if (!sock.destroyed) sock.write(Buffer.concat([head, d])); };
  t.viewers.add(send); send(2, Buffer.from(t.past)); const leave = () => t.viewers.delete(send); sock.on('close', leave).on('error', leave); let buf = Buffer.alloc(0);
  sock.on('data', (d) => { buf = Buffer.concat([buf, d]); for (;;) { if (buf.length < 6) return; let n = buf[1] & 127, at = 2; if (n === 126) { n = buf.readUInt16BE(2); at = 4; } else if (n === 127) return sock.destroy(); if (buf.length < at + 4 + n) return; const mask = buf.subarray(at, at + 4), body = Buffer.from(buf.subarray(at + 4, at + 4 + n).map((x, i) => x ^ mask[i & 3])), op = buf[0] & 15; buf = buf.subarray(at + 4 + n); if (op === 8) return sock.end(); if (op === 2) t.keys(body.toString()); } });
}

// ---- The web server ----
const TYPES = { html: 'text/html; charset=utf-8', js: 'text/javascript; charset=utf-8', css: 'text/css; charset=utf-8', svg: 'image/svg+xml', png: 'image/png', jpg: 'image/jpeg', webp: 'image/webp', woff2: 'font/woff2', json: 'application/json', webmanifest: 'application/manifest+json' };
const typeOf = (p) => TYPES[p.split('.').pop()] || 'application/octet-stream', disk = (dir, p) => { const f = resolve(ROOT, dir, `.${posix.normalize(`/${p}`)}`); return existsSync(f) && statSync(f).isFile() ? readFileSync(f) : null; };
const notice = (kind, title, say_, link, again = '') => ['text/html; charset=utf-8', Buffer.from(Object.entries({ kind, title, text: say_, link, again }).reduce((t, [k, v]) => t.replaceAll(`{{${k}}}`, v), read('ui/notice.html')))];
const AWAY = () => notice('offline', 'Your server is not answering', 'Either this device is offline or the server is. Nothing you did is lost. This page tries again every 20 seconds.', '<a href="/">Try now</a>', '<meta http-equiv="refresh" content="20;url=/">');
const frame = { 'access-control-allow-origin': '*', 'content-security-policy': 'sandbox allow-scripts allow-forms allow-pointer-lock' };
async function ask(res, { text: say_, chat, model, provider }) {
  const c = chats.find((x) => x.id === chat) || (chats.unshift({ id: hex(16), title: say_.trim().split('\n')[0].slice(0, 60), t: now(), provider, model, cost: 0, messages: [] }), chats[0]), answer = ANSWERS.find(([r]) => r.test(say_))[1];
  c.messages.push({ role: 'user', content: say_ }); res.writeHead(200, { 'content-type': 'application/x-ndjson' }); const line = (v) => res.write(`${JSON.stringify(v)}\n`); line({ chat: c.id, title: c.title });
  for (const w of answer.match(/\S+\s*/g)) { line({ t: w }); await new Promise((r) => { setTimeout(r, 22); }); if (res.destroyed) return; }
  c.messages.push({ role: 'assistant', content: answer }); c.t = now(); line({ done: { t: now(), provider, model, in: 40, out: 160, cost: 0, guess: false } }); res.end();
}
/** What an add-on's frame may ask for. The real server gives each frame its own key and checks every path. */
function addon(m, path, q, method, body) {
  const base_ = m.folder;
  if (path === '~/files') return { folder: base_, files: [...files].filter(([k, f]) => !f.dir && k.startsWith(`${base_}/`)).map(([k, f]) => ({ path: k.slice(base_.length + 1), size: f.size, when: f.mtime })) };
  if (path === '~/raw') return raw(files, posix.join(base_, q.path)); if (path === '~/data') { if (method === 'POST') m.data = JSON.parse(body); return m.data ?? null; } if (path === '~/notify') return OK;
  if (path === 'sdk.css') return ['text/css', Buffer.from([...(read('ui/css/base.css') + '\n' + read('ui/css/os.css')).matchAll(/^@font-face.*$/gm)].join('\n').replaceAll('../fonts/', 'fonts/') + '\n' + read('src/plugin-sdk.css'))];
  const own = path.startsWith('fonts/') ? `ui/${path}` : { 'sdk.js': 'src/plugin-sdk.js', 'pages.js': 'ui/js/pages.js' }[path], d = own ? readFileSync(join(ROOT, own)) : disk(`plugins/${m.id}`, path); return d ? [typeOf(path), d] : fail(404, 'No such file');
}
createServer(async (req, res) => {
  if (Date.now() > away[0] && Date.now() < away[1]) return req.socket.destroy(); // the server is off
  const u = new URL(req.url, 'http://x'), q = Object.fromEntries(u.searchParams), chunks = []; for await (const c of req) chunks.push(c);
  const body = Buffer.concat(chunks), type = req.headers['content-type'] || '', send = (code, v, more = {}) => { const [t, d] = Array.isArray(v) && Buffer.isBuffer(v[1]) ? v : ['application/json', Buffer.from(JSON.stringify(v))]; const m = /^bytes=(\d+)-(\d*)/.exec(req.headers.range || ''); if (m && code === 200) { const a = +m[1], z = m[2] ? +m[2] : d.length - 1; res.writeHead(206, { 'content-type': t, 'content-range': `bytes ${a}-${z}/${d.length}`, 'accept-ranges': 'bytes', 'content-length': z - a + 1, ...more }); return res.end(d.subarray(a, z + 1)); } res.writeHead(code, { 'content-type': t, 'content-length': d.length, ...more }); res.end(d); };
  try {
    if (u.pathname.startsWith('/p/')) { const [, , k, ...rest] = decodeURIComponent(u.pathname).split('/'); return send(200, addon(manifestOf(k), rest.join('/'), q, req.method, body), frame); }
    if (u.pathname === '/offline.html') return send(200, AWAY());
    if (!u.pathname.startsWith('/api/')) { const d = disk('ui', u.pathname === '/' ? 'index.html' : u.pathname); return d ? send(200, [typeOf(u.pathname === '/' ? '.html' : u.pathname), d], { 'cache-control': 'no-cache', ...(u.pathname.startsWith('/fonts/') ? { 'access-control-allow-origin': '*' } : {}) }) : send(404, notice('lost', 'There is nothing at this address', 'The link may be old, or a letter in it is missing.', '<a href="/">Go to the desktop</a>')); }
    const path = decodeURIComponent(u.pathname.slice(5)), at = /^scene\/(\w+)$/.exec(path);
    if (!signedIn && !at && !/^(public|health|auth\/(setup|setup\/check|login))$/.test(path)) return send(401, { error: 'Sign in first' });
    if (signedIn && !at && !/^(public|health|auth\/logout)$/.test(path)) may(`${req.method} ${path}`);
    if (at) return send(200, await scene(at[1], q), { 'cache-control': 'private, max-age=600' });
    const b = type.includes('json') && body.length ? JSON.parse(body) : {}; if (path === 'ai/ask') return await ask(res, b);
    for (const [m, r, f] of PATHS) { const x = m === req.method && r.exec(path); if (x) return send(200, await f({ p: x.slice(1), q, b, raw: body, type }) ?? null); }
    send(404, { error: `The demo has no answer for ${req.method} ${path}` });
  } catch (e) { if (!e.status) console.error(req.method, req.url, e); if (!res.headersSent) send(e.status || 500, { error: e.message }); else res.end(); }
}).on('upgrade', socket).listen(PORT, '127.0.0.1', () => console.log(`PraxelOS demo: http://localhost:${PORT}`));
