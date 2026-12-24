#!/usr/bin/env bash
# Installs PraxelOS on this Linux server, or brings a newer version. Settings, apps and data stay.
#
#   curl -fsSL https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh | sudo bash
#
# Options go behind it:  ... | sudo bash -s -- --listen 7800
# All of them:           ... | bash -s -- --help
set -euEo pipefail
export LC_ALL=C PATH="$PATH:/usr/local/sbin:/usr/sbin:/sbin"
umask 022

# A release fills this line in (deploy/release.sh). In the project it is empty: then the program has to lie next to this script.
version='' from='' sum_x86_64='' sum_aarch64=''

here="${BASH_SOURCE[0]:-}" # nothing when it comes through a pipe
program=/usr/local/bin/praxel-os data=/var/lib/praxel-os settings=/etc/praxel-os.env
next="$program.new.$$" # two installers at once must not take each other's file away
unit=/etc/systemd/system/praxel-os.service log=/var/log/praxel-os-install.log
owner='' listen='' docker='' remove=no ending=full
tmp='' dots='' line='' said=no was='' old='' at='' ask='' port='' new='' why=''

usage() {
  cat <<'EOF'
Installs PraxelOS on this Linux server, or brings a newer version. Settings, apps and data stay.

  --user NAME      the account it runs as. Otherwise yours if it may use sudo without a password, or else root
  --listen WHERE   a port, such as 7800, or an address and port, such as 192.168.1.20:7700.
                   Otherwise 127.0.0.1:7700, which only this server itself can reach
  --no-docker      leave Docker alone. The App Store needs it
  --docker         get Docker with an update, if you left it out the first time
  --tunnel         when you came with "ssh -L 7700:localhost:7700": the page opens on your computer right away
  --remove         take PraxelOS off again. Its data and your apps stay

What it changes: /usr/local/bin/praxel-os, /var/lib/praxel-os, /etc/systemd/system/praxel-os.service, and
/etc/praxel-os.env with --listen. It installs Docker and a few small tools if they are missing.
EOF
}

# The window may be gone while this still works, so talking to it never stops anything.
tell() { printf '%s\n' "$@" 2>/dev/null || true; }
bold() { if [ -t 1 ]; then tell $'\033[1m'"$*"$'\033[0m'; else tell "$*"; fi; }
die() {
  said=yes; undot
  printf '\nError: %s\n' "$*" >&2 || true
  exit 1
}
has() { command -v "$1" >/dev/null 2>&1; }
undot() {
  [ -n "$dots" ] || return 0
  kill "$dots" 2>/dev/null || true
  wait "$dots" 2>/dev/null || true
  dots=''
}
# Never stop without a word.
finish() {
  local code=$?
  trap - EXIT; undot
  [ -z "$tmp" ] || rm -rf "$tmp"
  rm -f "$next"
  [ "$code" = 0 ] || [ "$said" = yes ] || {
    printf '\n' >&2
    [ ! -s "$log" ] || tail -n 12 "$log" >&2
    printf '\nThe installer stopped%s. Everything it did is in %s\n' "${line:+ at line $line}" "$log" >&2
  }
}
# Long steps write to the log, and only dots appear here.
quietly() {
  printf '%s' "$1 "
  shift
  if [ -t 1 ]; then { while sleep 2; do printf .; done; } & dots=$!; fi
  ("$@") >>"$log" 2>&1 </dev/null
  undot; echo
}

options() {
  while [ $# -gt 0 ]; do
    case "$1" in
      --user | --listen)
        [ -n "${2:-}" ] || die "$1 needs something behind it. Try --help"
        if [ "$1" = --user ]; then owner=$2; else listen=$2; fi
        shift ;;
      --docker) docker=yes ;;
      --no-docker) docker=no ;;
      --tunnel) ending=tunnel ;;
      --from-script) ending=code ;; # deploy/to-server.ps1 says itself how to open the page
      --remove) remove=yes ;;
      --help | -h) usage; exit 0 ;;
      *) die "there is no option $1. Try --help" ;;
    esac
    shift
  done
}

check() {
  [ "$(uname -s)" = Linux ] || die "PraxelOS runs on a Linux server. Connect to it first, such as with  ssh you@your-server  and run this there."
  [ "$(id -u)" = 0 ] || die "this has to run as root. Put sudo in front of bash:  | sudo bash"
  [ -d /run/systemd/system ] || die "PraxelOS needs a Linux system that runs systemd, such as Ubuntu, Debian, Fedora or Oracle Linux."
  : >"$log"
}

# A backup or an update that PraxelOS is making right now ends first. It keeps a list of such work.
finished() { for _ in $(seq 300); do [ -s "$data/under-way.json" ] || break; sleep 2; done; }
let_it_finish() {
  systemctl is-active -q praxel-os && [ -s "$data/under-way.json" ] || return 0
  quietly "Waiting for something PraxelOS is still doing" finished
  [ ! -s "$data/under-way.json" ] || die "PraxelOS is still busy. Its app Activity shows with what. Run this again when that is finished. Until then PraxelOS stays as it is."
}

remove() {
  [ -e "$unit" ] || [ -e "$program" ] || die "PraxelOS is not installed here."
  let_it_finish
  owner="$(sed -n 's/^User=//p' "$unit" 2>/dev/null | tail -1 || true)"
  trap '' HUP # as in start: in PraxelOS' own Terminal the window closes now, and this has to go on
  systemctl disable --now praxel-os >>"$log" 2>&1 || true
  rm -f "$unit" "$program" "$program.old"
  systemctl daemon-reload
  bold "PraxelOS is removed. Your apps are still running."
  tell "Its settings, backups and the files of your apps are still in $data." "To install it again, run the same command without --remove."
  # Terminals that were kept go last: this may run in one of them.
  if [ -n "$owner" ] && has tmux; then runuser -u "$owner" -- tmux -L praxel kill-server >>"$log" 2>&1 || true; fi
}

# May this account use sudo without a password? -k: a password typed a minute ago does not count.
free() { [ -n "$1" ] && id "$1" >/dev/null 2>&1 && { [ "$(id -u "$1")" = 0 ] || runuser -u "$1" -- sudo -k -n true >/dev/null 2>&1; }; }

choose_user() {
  local now='' u
  [ ! -f "$unit" ] || now="$(sed -n 's/^User=//p' "$unit" | tail -1)"
  # That account may have another name by now, and the folder may be a link to a bigger disk.
  if [ -n "$now" ] && ! id "$now" >/dev/null 2>&1; then now=''; fi
  if [ -z "$now" ] && [ -d "$data" ]; then now="$(stat -Lc %U "$data")"; fi
  [ "$now" != UNKNOWN ] || die "the files in $data belong to an account this server does not have. Give them to yours first:  sudo chown -R YOUR_NAME $data"
  if [ -n "$now" ]; then
    [ -z "$owner" ] || [ "$owner" = "$now" ] || die "PraxelOS runs as $now here, and its files belong to that account. Leave --user out."
    owner=$now
    return
  fi
  if [ -n "$owner" ]; then
    id "$owner" >/dev/null 2>&1 || die "there is no account called $owner on this server."
    free "$owner" || why="Note: $owner cannot use sudo without a password, so services, updates, the firewall and power will show errors."
    return
  fi
  if [ -n "${SUDO_USER:-}" ] && [ "$SUDO_USER" != root ]; then
    if free "$SUDO_USER"; then owner=$SUDO_USER; return; fi
    why="It runs as root, because $SUDO_USER needs a password for sudo and services, updates and the firewall would not work."
  else
    # Signed in as root. Cloud servers come with an account for this.
    for u in ubuntu opc debian admin ec2-user cloud-user rocky almalinux fedora centos azureuser; do
      if free "$u"; then owner=$u; return; fi
    done
    why="It runs as root, because no other account here may use sudo without a password. So Files can read and change everything on this server."
  fi
  owner=root
}

# Where to knock to see whether something answers at this address.
knock() {
  port="${1##*:}" ask="${1%:*}"
  case "$ask" in 0.0.0.0) ask=127.0.0.1 ;; '[::]') ask=::1 ;; '['*) ask="${ask#[}"; ask="${ask%]}" ;; esac
}
choose_address() {
  if [ -f "$settings" ]; then old="$(sed -n 's/^PRAXEL_LISTEN=//p' "$settings" | tail -1 | tr -d "\"' \r")"; fi
  old="${old:-127.0.0.1:7700}"
  case "$listen" in
    '') at=$old ;;
    *[!0-9]*) at=$listen ;;
    *) at="127.0.0.1:$listen" ;;
  esac
  port="${at##*:}"; ask="${at%:*}"
  case "$port" in '' | *[!0-9]* | ??????*) port=0 ;; esac
  if [ -z "$ask" ] || [ "$ask" = "$at" ] || [ "$port" -lt 1 ] || [ "$port" -gt 65535 ]; then
    die "--listen takes a port, such as 7800, or an address and port, such as 192.168.1.20:7700."
  fi
  knock "$at"
  # The address a cloud shows for a server is often not on the server itself, and PraxelOS could not start with it.
  if [ -n "$listen" ] && [ -z "${ask//[0-9.]/}" ] && [ "${ask#127.}" = "$ask" ] && has ip; then
    case "$(ip -4 -o addr show)" in
      *" inet $ask/"* | *" inet $ask "*) ;;
      *) die "this server itself does not have the address $ask. It has: $(ip -4 -o addr show scope global | sed 's/.* inet \([0-9.]*\).*/\1/' | tr '\n' ' ')
In a cloud, use the private one of these. 0.0.0.0 stands for all of them." ;;
    esac
  fi
  # Better to know this now than after installing everything. On its own port it answers itself.
  if { [ "$port" != "${old##*:}" ] || ! systemctl is-active -q praxel-os; } && timeout 3 bash -c 'exec 3<>"/dev/tcp/$0/$1"' "$ask" "$port" 2>/dev/null; then
    die "something else on this server already uses port $port. Choose another one, such as  --listen 7800"
  fi
}

fetch() { # fetch ADDRESS FILE
  local safe=''
  case "$1" in https://*) safe='--proto =https --tlsv1.2' ;; esac
  # shellcheck disable=SC2086 # the two options are separate words
  if has curl; then curl -fsSL $safe --retry 3 --connect-timeout 20 --speed-limit 1000 --speed-time 30 "$1" -o "$2"
  elif has wget; then wget -q --tries=3 --timeout=20 "$1" -O "$2"
  else die "this needs curl or wget."; fi
}

# The program: the one next to this script, or the one of the release this script belongs to.
get_program() {
  local name sum='' file=''
  case "$(uname -m)" in
    x86_64 | amd64) name=praxel-os-x86_64 sum=$sum_x86_64 ;;
    aarch64 | arm64) name=praxel-os-aarch64 sum=$sum_aarch64 ;;
    *) die "there is no PraxelOS for this processor ($(uname -m)). It needs a 64-bit Intel, AMD or Arm one." ;;
  esac
  if [ -n "$here" ]; then file="$(dirname "$here")/$name"; fi
  same() { [ "$(sha256sum "$1" | cut -d' ' -f1)" = "$sum" ]; }
  # What is checked is a copy that no other account can change any more.
  if [ -n "$file" ] && [ -f "$file" ] && cp "$file" "$tmp/$name" && { [ -z "$from" ] || same "$tmp/$name"; }; then file="$tmp/$name"
  elif [ -n "$from" ]; then
    tell "Downloading PraxelOS $version"
    file="$tmp/$name"
    fetch "$from/$name" "$file" || die "the download from $from did not work. Is this server online, and is there room on its disk? Behind a proxy, write  | sudo -E bash"
    same "$file" || die "the download is damaged: its checksum is not the one of the release. Nothing was changed. Try again."
  else die "$name is missing. Put it into the same folder as this script."; fi
  install -D -m 755 "$file" "$next"
  new="$("$next" --version 2>>"$log")" || die "PraxelOS does not run on this server. The reason is in $log"
  new="${new##* }"
  if [ -x "$program" ]; then was="$("$program" --version 2>/dev/null || true)"; was="${was##* }"; fi
}

# A new server is often still busy with its own first updates.
apt() {
  local end=$((SECONDS + 1800))
  export DEBIAN_FRONTEND=noninteractive NEEDRESTART_MODE=l
  until apt-get -y -o DPkg::Lock::Timeout=600 "$@" 2>&1 | tee "$tmp/apt"; do
    if [ "$SECONDS" -gt "$end" ] || ! grep -q 'Could not get lock\|Unable to lock' "$tmp/apt"; then return 1; fi
    sleep 10
  done
}
missing() {
  local c
  for c in curl git tmux openssl ssh tar gzip unzip ps crontab; do has "$c" || printf '%s ' "$c"; done
}
# Used by kept terminals, projects, certificate checks, backups, other servers and the schedule.
install_tools() {
  local c l=()
  for c in "$@"; do
    case "$c" in
      ssh) if has apt-get; then c=openssh-client; else c=openssh-clients; fi ;;
      ps) if has apt-get; then c=procps; else c=procps-ng; fi ;;
      crontab) if has apt-get; then c=cron; else c=cronie; fi ;;
    esac
    l+=("$c")
  done
  if has apt-get; then
    apt update || echo "Going on with the package lists that are here"
    apt install --no-install-recommends ca-certificates "${l[@]}" || true
  elif has dnf; then dnf install -y "${l[@]}" || true; fi
  # It does not start by itself everywhere.
  case " ${l[*]} " in
    *' cron '*) systemctl enable --now cron || true ;;
    *' cronie '*) systemctl enable --now crond || true ;;
  esac
}
docker_here() { has docker && docker compose version >/dev/null 2>&1; }
# A Docker that is already here stays as it is, and only gets the compose plugin if it lacks it.
install_docker() {
  local id='' like='' name='' engine=(docker-ce docker-ce-cli containerd.io) web=https://download.docker.com/linux
  if has docker; then engine=(); fi
  # shellcheck disable=SC1091
  id="$(. /etc/os-release; echo "${ID:-}")" like="$(. /etc/os-release; echo " ${ID:-} ${ID_LIKE:-} ")"
  if has apt-get; then
    apt update || echo "Going on with the package lists that are here"
    if [ "$(dpkg-query -W -f '${db:Status-Status}' docker-ce 2>/dev/null || true)" != installed ] && apt-cache show docker-compose-v2 >/dev/null 2>&1; then
      if has docker; then apt install docker-compose-v2; else apt install docker.io docker-compose-v2; fi
    elif grep -rqs '^[^#]*download\.docker\.com' /etc/apt/sources.list /etc/apt/sources.list.d; then
      # Docker's own list is here already. A second one with another key would keep apt from working at all.
      apt install "${engine[@]}" docker-compose-plugin
    else
      case "$like" in
        *' ubuntu '*) name="ubuntu $(. /etc/os-release; echo "${UBUNTU_CODENAME:-${VERSION_CODENAME:-}}")" ;;
        *) name="debian $(. /etc/os-release; echo "${DEBIAN_CODENAME:-${VERSION_CODENAME:-}}")" ;;
      esac
      # A list for a system Docker does not know, such as Debian testing or Kali, would spoil every later apt update.
      fetch "$web/${name% *}/dists/${name#* }/Release" "$tmp/release" || {
        echo "Docker has no packages for this system ($name). Install Docker and its compose plugin yourself first, or add --no-docker"
        return 1
      }
      install -d -m 755 /etc/apt/keyrings
      fetch "$web/${name% *}/gpg" /etc/apt/keyrings/docker.asc
      chmod a+r /etc/apt/keyrings/docker.asc
      echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] $web/$name stable" >/etc/apt/sources.list.d/docker.list
      apt update
      apt install "${engine[@]}" docker-compose-plugin
    fi
  elif has dnf && [ "$id" != amzn ]; then
    if [ "$id" = fedora ]; then name=fedora; else name=centos; fi
    [ -f /etc/yum.repos.d/docker-ce.repo ] || fetch "$web/$name/docker-ce.repo" /etc/yum.repos.d/docker-ce.repo
    dnf install -y "${engine[@]}" docker-compose-plugin
  else
    echo "This installer does not know how to get Docker on this system."
    return 1
  fi
  systemctl enable --now docker || true # get_helpers looks whether it runs
}
# Whoever left Docker out the first time does not get it with the next version.
docker_wanted() { [ "$docker" = yes ] || { [ -z "$docker" ] && [ -z "$was" ]; }; }
# Better to say no now than after changing half of the server.
docker_fits() {
  local id name
  # shellcheck disable=SC1091
  id="$(. /etc/os-release; echo "${ID:-}")" name="$(. /etc/os-release; echo "${PRETTY_NAME:-this system}")"
  case "$(command -v docker || true) $(docker --version 2>/dev/null || true)" in
    *podman*) die "the docker command of this server is Podman, and the App Store needs Docker itself.
Take that command away and run this again. Podman itself stays:  sudo $(if has dnf; then echo dnf; else echo apt; fi) remove podman-docker
Or leave the App Store out, with  --no-docker" ;;
    /snap/*) die "Docker is here as a snap, and a snap cannot read $data, where the files of your apps will be.
Replace it and run this again. This deletes the containers it has:  sudo snap remove docker
Or leave the App Store out, with  --no-docker" ;;
  esac
  if docker_here || has apt-get || { has dnf && [ "$id" != amzn ]; }; then return 0; fi
  die "this installer cannot get Docker on $name, and the App Store needs it.
Install Docker and its compose plugin yourself and run this again, or leave the App Store out, with  --no-docker"
}
get_helpers() {
  local need left
  if docker_wanted; then docker_fits; fi
  need="$(missing)"
  if [ -n "$need" ]; then
    # shellcheck disable=SC2086 # one word for each tool
    quietly "Installing ${need% }" install_tools $need
    left="$(missing)"
    [ -z "$left" ] || tell "Note: ${left% } could not be installed. What needs it will say so."
  fi
  if ! docker_wanted; then
    [ "$docker" = no ] || docker_here || tell "Docker is left out, as it was. To get it for the App Store, run this once more with --docker"
    return 0
  fi
  if ! docker_here; then
    quietly "Installing Docker, which takes a minute or two" install_docker
    docker_here || die "Docker is installed but does not work yet. Its messages are in $log"
  fi
  # On some systems it neither starts after its installation nor with the server.
  docker ps >/dev/null 2>&1 || systemctl enable --now docker >>"$log" 2>&1 || true
  docker ps >/dev/null 2>&1 || tell "Note: Docker is installed but does not start, so the App Store has to wait. Often a restart of the server helps:  sudo reboot"
}

put_in_place() {
  local home
  home="$(getent passwd "$owner" | cut -d: -f6)"
  # Lets it manage apps without asking sudo every few seconds, which would fill the system log.
  if [ "$owner" != root ] && getent group docker >/dev/null; then usermod -aG docker "$owner"; fi
  install -d -m 700 -o "$owner" -g "$(id -gn "$owner")" "$data"
  if [ -n "$listen" ]; then
    if [ -e "$settings" ]; then cp -p "$settings" "$tmp/settings"; else install -m 600 /dev/null "$settings"; fi
    sed -i '/^PRAXEL_LISTEN=/d' "$settings"
    [ -z "$(tail -c 1 "$settings")" ] || echo >>"$settings"
    echo "PRAXEL_LISTEN=$at" >>"$settings"
  fi
  if [ -x "$program" ]; then cp -f "$program" "$program.old"; fi
  mv -f "$next" "$program"
  cat >"$unit" <<EOF
[Unit]
Description=PraxelOS, the web desktop for this server
After=network-online.target docker.service
Wants=network-online.target
# Keep trying: a private network address may only appear a while after boot.
StartLimitIntervalSec=0

[Service]
User=$owner
WorkingDirectory=$home
Environment=HOME=$home PRAXEL_DATA=$data
# Your own settings, such as PRAXEL_LISTEN=127.0.0.1:7800. This file survives updates.
EnvironmentFile=-$settings
ExecStart=$program
Restart=always
RestartSec=2
# A copy or an update that is under way may end first.
TimeoutStopSec=90
# One program in the Terminal that takes too much memory ends alone.
OOMPolicy=continue
# Terminals that are kept go on while PraxelOS itself restarts.
KillMode=process
# Each visitor, terminal and program it starts uses a few.
LimitNOFILE=65536

[Install]
WantedBy=multi-user.target
EOF
}

answers() {
  local n
  for n in $(seq 60); do
    # shellcheck disable=SC2016 # that shell fills it in
    if timeout 5 bash -c 'exec 3<>"/dev/tcp/$0/$1" && printf "GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n" >&3 && grep -q "\"status\":\"ok\"" <&3' "$ask" "$port" 2>/dev/null; then return 0; fi
    # It says at once when it cannot start at all.
    if [ "$n" -gt 8 ] && ! systemctl is-active -q praxel-os; then return 1; fi
    sleep 0.5
  done
  return 1
}
start() {
  local reason
  trap '' HUP # in PraxelOS' own Terminal the window closes with the old version, and this has to go on
  systemctl daemon-reload
  systemctl enable praxel-os >>"$log" 2>&1
  systemctl restart praxel-os
  if answers; then rm -f "$program.old"; return 0; fi
  reason="$(journalctl -u praxel-os -n 40 -o cat --no-pager 2>/dev/null | sed -n 's/^praxel-os: //p' | tail -1 || true)"
  # The address goes back to what it was, too. Otherwise the next try would fail in the same way.
  if [ -n "$listen" ]; then
    if [ -e "$tmp/settings" ]; then cp -p "$tmp/settings" "$settings"; else rm -f "$settings"; fi
    knock "$old"
  fi
  if [ -n "$was" ] && [ -x "$program.old" ]; then
    mv -f "$program.old" "$program"
    systemctl restart praxel-os
    if answers; then die "version $new did not start, so $was runs again.${reason:+ It said: $reason}"; fi
  else
    systemctl disable --now praxel-os >>"$log" 2>&1 || true
  fi
  die "PraxelOS did not start.${reason:+ It said: $reason}
To see more:  sudo journalctl -u praxel-os -n 50"
}

# The address people use for this server, if it can be told from here. Inside a cloud's own network it cannot.
address() {
  local a
  a="$(ip -4 route get 1.1.1.1 2>/dev/null | sed -n 's/.* src \([0-9.]*\).*/\1/p' | head -1 || true)"
  case "$a" in
    '' | 10.* | 127.* | 169.254.* | 172.1[6-9].* | 172.2[0-9].* | 172.3[01].* | 100.6[4-9].* | 100.[7-9][0-9].* | 100.1[01][0-9].* | 100.12[0-7].*) echo YOUR_SERVER_IP ;;
    *) echo "$a" ;;
  esac
}
guide() {
  case "$from" in
    https://github.com/*/releases/*) echo "${from%%/releases/*}/blob/main/docs/install.md" ;;
    *) echo docs/install.md ;;
  esac
}
# A firewall that would keep everyone out of that port, with the command that opens it.
closed() {
  local rules
  if has firewall-cmd && firewall-cmd --state >/dev/null 2>&1; then
    firewall-cmd -q --query-port="$port/tcp" 2>/dev/null || echo "sudo firewall-cmd --permanent --add-port=$port/tcp && sudo firewall-cmd --reload"
  elif has ufw; then
    rules="$(ufw status 2>/dev/null || true)"
    case "$rules" in
      *'Status: active'*) grep -q "^$port\(/tcp\)\? .*ALLOW" <<<"$rules" || echo "sudo ufw allow $port/tcp" ;;
    esac
  fi
}
goodbye() {
  local code='' to open
  if [ -f "$data/setup-code" ]; then code="$(cat "$data/setup-code")"; fi
  to="$(address)"
  tell ''
  if [ -n "$was" ] && [ "$was" != "$new" ]; then bold "PraxelOS $new is running. It was $was before."; else bold "PraxelOS $new is running."; fi
  [ -z "$why" ] || tell "$why"
  if [ -n "$was" ] && [ -z "$code" ] && [ "$at" = "$old" ]; then tell "Reload its page in your browser."; return; fi
  if [ "$ending" = full ]; then
    case "$at" in
      127.* | localhost:* | '[::1]'*)
        tell '' "Only this server itself can reach it. On your own computer, run this and leave that window open:" '' "  ssh -L $port:localhost:$port ${SUDO_USER:-root}@$to" ''
        [ "$to" != YOUR_SERVER_IP ] || tell "YOUR_SERVER_IP is the address you use for SSH." ''
        tell "Then open    http://localhost:$port" ;;
      *)
        case "$at" in 0.0.0.0:* | '[::]:'*) to="$to:$port" ;; *) to=$at ;; esac
        tell '' "Open         http://$to" ;;
    esac
  elif [ "$ending" = tunnel ]; then tell '' "Now open     http://localhost:$port   on your own computer, and leave this window open."; fi
  if [ -n "$code" ]; then bold "Setup code   $code"; fi
  case "$at" in
    127.* | localhost:* | '[::1]'*) ;;
    *)
      open="$(closed)"
      [ -z "$open" ] || tell '' "This server's firewall still closes that port. To open it:" '' "  $open"
      tell '' "Careful: everyone who can reach that address gets the sign-in page, and without https a password can be read" "on the way. How to reach it safely from anywhere:  $(guide)" ;;
  esac
  tell ''
}

main() {
  options "$@"
  check
  if [ "$remove" = yes ]; then remove; return; fi
  tmp="$(mktemp -d)"
  choose_user
  choose_address
  get_program
  get_helpers
  let_it_finish
  tell "Starting PraxelOS"
  put_in_place
  start
  goodbye
}
trap finish EXIT
trap 'line=$LINENO' ERR
# In brackets, so a download that broke off halfway does nothing at all.
{ main "$@"; exit 0; }
