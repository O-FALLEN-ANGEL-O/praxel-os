#!/usr/bin/env bash
# Installs, updates and removes PraxelOS the way a stranger does, with the one line from the README, and tries what can go
# wrong. It makes a fresh server in Docker (tests/server.sh) and takes it away at the end. KEEP=1 leaves it.
#   bash tests/install.sh                 Ubuntu 24.04
#   LINUX=oracle bash tests/install.sh    Oracle Linux 9
#   LINUX=debian bash tests/install.sh    Debian 13 with only root and no Docker
# The finished program has to be in dist/. A small web server stands in for GitHub.
set -euo pipefail
cd "$(dirname "$0")/.."
export MSYS_NO_PATHCONV=1
case "${LINUX:-ubuntu}" in
  oracle) vm=praxel-vm-oracle user=opc sudo='sudo ' ;;
  debian) vm=praxel-vm-debian user=root sudo='' ;;
  *) vm=praxel-vm user=ubuntu sudo='sudo ' ;;
esac
web="$vm-web" kit="tests/.release" version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
good=0 bad=0 out='' code=0
inside() { docker exec -i "$vm" "$@"; }
root() { inside bash -c "$1" 2>&1; }
yes_if() { if "$@" >/dev/null 2>&1; then echo yes; else echo no; fi; }
says() { case "$out" in *"$1"*) echo yes ;; *) echo no ;; esac; }
same() { if [ "$1" = "$2" ]; then echo yes; else echo no; fi; }
ok() {
  if [ "$2" = yes ]; then good=$((good + 1)); echo "ok   $1"; return; fi
  bad=$((bad + 1)); echo "FAIL $1"; printf '%s\n' "${3:-$out}" | tail -n 15 | sed 's/^/       /'
}
# run FOLDER [OPTIONS]: the line from the README, typed by the user of the server.
run() {
  local from="$1"; shift
  out="$(docker exec -u "$user" "$vm" bash -c "curl -fsSL http://$ip/$from/install.sh | ${sudo}bash${*:+ -s -- $*}" 2>&1 </dev/null)" && code=0 || code=$?
}
health() { root "curl -fs --max-time 5 http://127.0.0.1:${1:-7700}/api/health" || true; }
runs() { case "$(health "${1:-7700}")" in *'"ok"'*) echo yes ;; *) echo no ;; esac; }
mark() { root 'sha256sum /usr/local/bin/praxel-os /etc/systemd/system/praxel-os.service 2>/dev/null; systemctl show praxel-os -p ExecMainStartTimestampMonotonic -p User --value; ls -la /var/lib/praxel-os 2>/dev/null | wc -l'; }
enter() { # does the password from the beginning still open it?
  root "curl -s -o /dev/null -w '%{http_code}' -H 'x-praxel: 1' -H 'content-type: application/json' -d '{\"password\":\"$password\"}' http://127.0.0.1:7700/api/auth/login"
}
end() { [ -n "${KEEP:-}" ] || { bash tests/server.sh down; docker rm -f "$web" >/dev/null; rm -rf "$kit"; }; }

docker rm -f "$web" "$vm" >/dev/null 2>&1 || true
bash tests/server.sh bare >/dev/null
trap end EXIT
docker run -d --name "$web" nginx:alpine >/dev/null
ip="$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$web")"
arch="$(inside uname -m | tr -d '\r')"

# Three releases: a good one, one that was damaged on its way, and one whose program does not start.
rm -rf "$kit"; mkdir -p "$kit/new" "$kit/broken"
for a in x86_64 aarch64; do
  if [ "$a" = "$arch" ]; then cp "dist/praxel-os-$a" "$kit/new/"; else echo "praxel-os $version" >"$kit/new/praxel-os-$a"; fi
  printf '#!/bin/sh\n[ "$1" = --version ] && exec echo praxel-os 99.0.0\necho "praxel-os: this one is broken on purpose" >&2\nexit 1 # praxel-os %s\n' "$version" >"$kit/broken/praxel-os-$a"
done
DIST="$kit/new" bash deploy/release.sh "http://$ip/new" --packed >/dev/null
DIST="$kit/broken" bash deploy/release.sh "http://$ip/broken" --packed >/dev/null
mkdir "$kit/damaged"; cp "$kit/new/praxel-os-$arch" "$kit/damaged/"; printf 'x' >>"$kit/damaged/praxel-os-$arch"
sed "s#http://$ip/new'#http://$ip/damaged'#" "$kit/new/install.sh" >"$kit/damaged/install.sh"
printf 'server { listen 80; root /www; location ~ ^/latest/download/(.+)$ { return 302 /new/$1; } }\n' >"$kit/default.conf"
docker cp -q "$kit/default.conf" "$web:/etc/nginx/conf.d/default.conf"; docker cp -q "$kit" "$web:/www"
# It was only just started, and may not take orders yet.
docker exec "$web" sh -c 'chmod -R a+rX /www; for _ in $(seq 40); do nginx -s reload && exit; sleep 0.25; done; exit 1' >/dev/null 2>&1 ||
  { echo "The web server for the test does not start" >&2; exit 1; }
for _ in $(seq 20); do inside curl -fs -o /dev/null "http://$ip/latest/download/install.sh" -L && break; sleep 0.3; done

echo "-- the first time"
out="$(docker run --rm --entrypoint bash "${vm/praxel-/praxel-test}" -c "curl -fsSL http://$ip/new/install.sh | bash" 2>&1)" && code=0 || code=$?
ok "a system without systemd is told what it needs" "$(says 'needs a Linux system that runs systemd')"
if [ -n "$sudo" ]; then sudo='' run new; sudo='sudo '; ok "without sudo it says how" "$(says 'Put sudo in front of bash')"; fi
# In its real place, because sudo on Oracle Linux does not look into /usr/local.
root 'cd /usr/bin; mv uname uname.real; printf "#!/bin/sh\n[ \"\$1\" = -m ] && exec echo riscv64\nexec /usr/bin/uname.real \"\$@\"\n" >uname; chmod 755 uname'
run new; ok "a processor it has no program for is named" "$(says 'there is no PraxelOS for this processor (riscv64)')"
root 'printf "#!/bin/sh\nexec echo Darwin\n" >/usr/bin/uname'; run new; ok "a Mac is told to connect to the server first" "$(says 'runs on a Linux server. Connect to it first')"
root 'mv -f /usr/bin/uname.real /usr/bin/uname'
for w in abc 0 70000 1.2.3.4 :7700 1.2.3.4:x; do run new --listen "$w"; [ "$(says 'takes a port')" = yes ] || break; done; ok "a wrong address is refused" "$(says 'takes a port')" "$w: $out"
run new --colour red; ok "an unknown option is refused" "$(says 'there is no option --colour')"
size="$(wc -c <"$kit/new/install.sh")"
for n in 300 4000 $((size / 2)) $((size - 40)) $((size - 14)) $((size - 3)); do root "curl -fsSL http://$ip/new/install.sh | head -c $n | bash" >/dev/null || true; done
ok "half of the installer does nothing" "$(yes_if root '[ ! -e /usr/local/bin/praxel-os ] && [ ! -e /etc/systemd/system/praxel-os.service ] && [ ! -e /var/lib/praxel-os ]')"
if [ "$user" = root ]; then
  root 'printf "#!/bin/sh\necho podman version 5.4.0\n" >/usr/bin/docker; chmod 755 /usr/bin/docker'
  run new; ok "Podman in place of Docker is named before anything changes" "$(same "$(says 'the docker command of this server is Podman')$(yes_if root '[ -e /usr/local/bin/praxel-os ]')" yesno)"; root 'rm /usr/bin/docker'
  run new --no-docker; ok "it can leave Docker alone" "$(same "$code$(yes_if inside sh -c 'command -v docker')" 0no)"; ok "and runs without it" "$(runs)"; ok "it says that it runs as root, and why" "$(says 'It runs as root, because no other account')"
  run new; ok "a newer version leaves it alone too, and says how to get it" "$(same "$code$(yes_if inside sh -c 'command -v docker')$(says 'once more with --docker')" 0noyes)"
  with=--docker
fi
run latest/download ${with:-}; ok "one line installs it" "$(same "$code" 0)"; ok "it runs" "$(runs)"
echo "$out" | sed 's/^/       /'
ok "it says how to open it" "$(says "ssh -L 7700:localhost:7700 $user@")"; ok "and shows the setup code" "$(says "$(inside praxel-os setup-code | tr -d '\r')")"
ok "it runs as $user" "$(same "$(root 'systemctl show praxel-os -p User --value')" "$user")"; ok "it starts with the server" "$(yes_if inside systemctl is-enabled praxel-os)"
ok "only that account can look into its folder" "$(same "$(root 'stat -c "%a %U" /var/lib/praxel-os /var/lib/praxel-os/secret.key')" "700 $user
600 $user")" "$(root 'stat -c "%a %U" /var/lib/praxel-os /var/lib/praxel-os/secret.key')"
ok "only the server itself reaches it" "$(same "$(root "ss -ltnH 'sport = :7700' | awk '{print \$4}'")" 127.0.0.1:7700)" "$(root 'ss -ltn')"
ok "Docker and its compose plugin work" "$(yes_if docker exec -u "$user" "$vm" bash -lc 'docker info && docker compose version')"
ok "the small tools are there" "$(yes_if root 'for c in curl git tmux openssl ssh tar gzip unzip ps crontab; do command -v $c || exit 1; done')"; ok "and the schedule runs" "$(yes_if root 'systemctl is-active cron || systemctl is-active crond')"
ok "nothing is left lying around" "$(yes_if root '[ -z "$(ls /usr/local/bin/praxel-os.* /tmp/tmp.* 2>/dev/null)" ]')"

echo "-- the same line again"
password="$(head -c 18 /dev/urandom | base64 | tr '+/' 'ab')"
root "curl -fs -o /dev/null -H 'x-praxel: 1' -H 'content-type: application/json' -d '{\"code\":\"$(inside praxel-os setup-code | tr -d '\r')\",\"password\":\"$password\"}' http://127.0.0.1:7700/api/auth/setup"
root "sed 's/praxel-os $version/praxel-os 0.0.1/' /usr/local/bin/praxel-os >/tmp/older && install -m 755 /tmp/older /usr/local/bin/praxel-os.x && mv /usr/local/bin/praxel-os.x /usr/local/bin/praxel-os && rm /tmp/older && systemctl restart praxel-os"
run latest/download; ok "it brings a newer version" "$(says "PraxelOS $version is running. It was 0.0.1 before.")"; ok "without asking for setup again" "$(same "$(says 'Setup code')" no)"
ok "the password stays" "$(same "$(enter)" 200)" "$(enter)"
before="$(mark)"
run damaged; ok "a damaged download is refused" "$(says 'the download is damaged')"; ok "and changes nothing" "$(same "$(mark)" "$before")" "$before
$(mark)"
if [ "$user" != root ]; then run new --user root; ok "it does not change its account behind your back" "$(says "PraxelOS runs as $user here")"; fi
run new --user nobody-here; ok "nor to one that does not exist" "$(says "PraxelOS runs as $user here")"
ok "still nothing has changed" "$(same "$(mark)" "$before")"
run broken; ok "a version that does not start gives way to the one before" "$(says "version 99.0.0 did not start, so $version runs again. It said: this one is broken on purpose")"; ok "which runs, with the same password" "$(same "$(runs)$(enter)" yes200)"

echo "-- another address"
root 'echo "# mine" >/etc/praxel-os.env; printf "OTHER=1" >>/etc/praxel-os.env'
run new --listen 7800; ok "it moves to another port" "$(same "$code$(runs 7800)$(runs 7700)" 0yesno)"
ok "and leaves your other settings alone" "$(same "$(root 'cat /etc/praxel-os.env')" "# mine
OTHER=1
PRAXEL_LISTEN=127.0.0.1:7800")" "$(root 'cat /etc/praxel-os.env')"
run new; ok "an update keeps the port" "$(same "$code$(runs 7800)" 0yes)"
root 'mkdir -p /tmp/other; PRAXEL_LISTEN=127.0.0.1:7900 PRAXEL_DATA=/tmp/other setsid /usr/local/bin/praxel-os >/dev/null 2>&1 </dev/null & sleep 1.5'
before="$(mark)"; run new --listen 7900; ok "a port that is taken is refused" "$(says 'already uses port 7900')"; ok "before anything changes" "$(same "$(mark)$(root 'tail -1 /etc/praxel-os.env')" "${before}PRAXEL_LISTEN=127.0.0.1:7800")"
run new --listen 203.0.113.7:7700; ok "an address the server does not have is refused, with the ones it has" "$(says "does not have the address 203.0.113.7. It has: $(root "hostname -I | cut -d' ' -f1" | tr -d '\r')")"; ok "before anything changes" "$(same "$(mark)$(root 'tail -1 /etc/praxel-os.env')" "${before}PRAXEL_LISTEN=127.0.0.1:7800")"
run broken --listen 7850; ok "a version that does not start takes its address back too" "$(same "$(says "so $version runs again")$(runs 7800)$(root 'tail -1 /etc/praxel-os.env')" "yesyesPRAXEL_LISTEN=127.0.0.1:7800")"
if inside firewall-cmd --state >/dev/null 2>&1; then run new --listen 0.0.0.0:7801; ok "a firewall that keeps the port closed is named" "$(says 'sudo firewall-cmd --permanent --add-port=7801/tcp')"; fi
run new --listen 0.0.0.0:7700; ok "an open address comes with a warning" "$(says 'Careful: everyone who can reach that address')"; ok "and works" "$(runs)"
own="$(root "hostname -I | cut -d' ' -f1" | tr -d '\r')"
run new --listen "$own:7700"; ok "one address of its own works, and tunnels still find it on the server itself" "$(same "$code$(runs)$(root "curl -fs --max-time 5 http://$own:7700/api/health")" '0yes{"status":"ok"}')" "$out $(root 'ss -ltnH')"
run new --listen 7700; ok "and back" "$(same "$code$(root "ss -ltnH 'sport = :7700' | awk '{print \$4}'")" 0127.0.0.1:7700)"

echo "-- in the middle of a backup"
key=1 # the page's own key: signing in answers with it
call() { root "curl -s -b /tmp/jar -c /tmp/jar -H 'x-praxel: $key' -H 'content-type: application/json' ${2:+-d '$2'} http://127.0.0.1:7700/api/$1"; }
copies() { root 'cd /var/lib/praxel-os/backups/*big* 2>/dev/null && for f in *; do case "$f" in *.part) echo half ;; *) gzip -t "$f" && echo whole ;; esac; done' | tr '\n' ' '; }
backup() { call backups '{"action":"backup","kind":"folder","target":"/srv/big"}' >/dev/null; for _ in $(seq 40); do case "$(copies)" in *half*) return ;; esac; sleep 0.1; done; }
root 'mkdir -p /srv/big && head -c 250000000 /dev/urandom >/srv/big/data'; key="$(call auth/login "{\"password\":\"$password\"}" | sed -n 's/.*"key":"\([^"]*\)".*/\1/p')"
backup; run new; ok "an update waits for a backup" "$(says 'Waiting for something PraxelOS is still doing')"; ok "which is whole afterwards" "$(same "$code$(copies)" '0whole ')" "$(copies)"
backup; root 'systemctl kill -s KILL praxel-os'; for _ in $(seq 40); do sleep 0.5; [ "$(runs)" = no ] || break; done; sleep 1
ok "after a crash the half copy is gone" "$(same "$(copies)" 'whole ')" "$(copies)"; out="$(call messages)"; ok "and a message says so" "$(says 'Not finished: Back up /srv/big')"

echo "-- off and on again"
root "${sudo:+runuser -u $user --} tmux -L praxel new-session -d -s kept"; kept="$(yes_if root 'pgrep -f "^tmux -L praxel"')"
run new --remove; ok "terminals that were kept end when it is removed" "$(same "$kept$(yes_if root 'pgrep -f "^tmux -L praxel"')" yesno)"; ok "it can be removed" "$(same "$code$(runs)" 0no)"; ok "its data stays" "$(yes_if root '[ -f /var/lib/praxel-os/auth.json ] && [ ! -e /usr/local/bin/praxel-os ] && [ ! -e /etc/systemd/system/praxel-os.service ]')"
run new --remove; ok "removing it twice says so" "$(says 'PraxelOS is not installed here')"
root 'chown 4242 /var/lib/praxel-os'; run new; ok "files of an unknown account are not touched" "$(says 'belong to an account this server does not have')"; root "chown $user /var/lib/praxel-os"
root "pkill -f '^/usr/local/bin/praxel-os'" || true # the one that took port 7900
root 'mv /var/lib/praxel-os /srv/praxel-os; ln -s /srv/praxel-os /var/lib/praxel-os' # moved to a bigger disk
run latest/download --tunnel; ok "installing it again brings everything back" "$(same "$code$(runs)$(enter)" 0yes200)"
docker restart -t 20 "$vm" >/dev/null; for _ in $(seq 80); do [ "$(runs)" = no ] || break; sleep 0.5; done; ok "it is back after the server restarts" "$(runs)"

if [ "$user" = ubuntu ]; then
  echo "-- a home server, where sudo asks for a password"
  run new --remove; root 'rm -rf /var/lib/praxel-os /etc/praxel-os.env; useradd -m -s /bin/bash -G sudo anna; echo anna:only-for-tests | chpasswd'
  out="$(docker exec -u anna "$vm" bash -c "cd && curl -fsSLO http://$ip/new/install.sh && echo only-for-tests | sudo -S bash install.sh" 2>&1)" && code=0 || code=$?
  ok "it runs as root there" "$(same "$code$(root 'systemctl show praxel-os -p User --value')" 0root)"; ok "and says why" "$(says 'It runs as root, because anna needs a password for sudo')"; ok "the line to open it names anna" "$(says 'ssh -L 7700:localhost:7700 anna@')"
fi
if [ "$user" = root ]; then
  echo "-- wget in place of curl"
  root 'apt-get install -yq --no-install-recommends wget >/dev/null 2>&1; rm -rf /var/lib/praxel-os; mv /usr/bin/curl /usr/bin/curl.off'
  out="$(root "wget -qO- http://$ip/new/install.sh | bash")" && code=0 || code=$?; root 'mv /usr/bin/curl.off /usr/bin/curl'; ok "it installs with wget too" "$(same "$code$(runs)" 0yes)"
fi
echo; echo "$good passed, $bad failed"
[ "$bad" = 0 ]
