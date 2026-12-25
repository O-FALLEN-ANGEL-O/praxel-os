#!/usr/bin/env bash
# A disposable server in Docker, so the tests have something they may break.
#   bash tests/server.sh up [PROGRAM]      start it and install PraxelOS (default: dist/praxel-os-<this machine>)
#   bash tests/server.sh put [PROGRAM]     install another build on it
#   bash tests/server.sh arm [PROGRAM]     run the Arm build on it, in an emulator (Ubuntu only; put ends it)
#   bash tests/server.sh test [GROUP...]   try the features (tests/e2e.mjs). "account" and "update" run only when named
#   bash tests/server.sh attack [GROUP...] try to break in (tests/attack.mjs)
#   bash tests/server.sh fresh             forget wrong passwords, so the tests can sign in again
#   bash tests/server.sh bare              start it without PraxelOS, to try deploy/to-server.ps1 on it
#   bash tests/server.sh first             choose its password, after bare and to-server.ps1
#   bash tests/server.sh down              remove it, with everything on it (its image stays)
# It is Ubuntu 24.04. With LINUX=oracle in front it is Oracle Linux 9, and with LINUX=debian a Debian 13 that has only
# root. They can run side by side. tests/install.sh tries the installer on them.
set -euo pipefail
cd "$(dirname "$0")/.."
export MSYS_NO_PATHCONV=1 # Git Bash on Windows would change the paths inside the server
case "${LINUX:-ubuntu}" in
  oracle) vm=praxel-vm-oracle user=opc file=tests/Dockerfile.oracle web=7701 ssh=7723 secret=tests/.password-oracle ;;
  debian) vm=praxel-vm-debian user=root file=tests/Dockerfile.debian web=7702 ssh=7724 secret=tests/.password-debian ;;
  *) vm=praxel-vm user=ubuntu file=tests/Dockerfile web=7700 ssh=7722 secret=tests/.password ;;
esac
image="${vm/praxel-/praxel-test}" port="${PORT:-$web}" key=tests/.key home="/home/$user"
[ "$user" != root ] || home=/root
inside() { docker exec -i "$vm" "$@"; }
answers() { for _ in $(seq 60); do curl -fs "http://localhost:$port/api/health" >/dev/null && return; sleep 0.5; done; echo "It does not answer" >&2; return 1; }
start() {
  docker image inspect "$image" >/dev/null 2>&1 || docker build -q -t "$image" -f "$file" tests >/dev/null
  docker run -d --name "$vm" --hostname oracle-test --privileged --cgroupns=private --tmpfs /run --tmpfs /tmp \
    -v "$vm-docker:/var/lib/docker" -v "$vm-images:/var/lib/containerd" \
    -p "127.0.0.1:$web:7700" -p "127.0.0.1:$ssh:22" --add-host host.docker.internal:host-gateway "$image" >/dev/null
  for _ in $(seq 60); do case "$(inside systemctl is-system-running 2>/dev/null || true)" in *running* | *degraded*) break ;; esac; sleep 0.5; done
  # Docker lays a file of its own over the name of the server, and nobody can replace that. A real server has none.
  inside sh -c 'n=$(uname -n); umount /etc/hostname 2>/dev/null; echo "$n" > /etc/hostname'
  # The rules an Ubuntu server on Oracle Cloud starts with: SSH only, and nothing is forwarded except what Docker
  # allows. The test port is added for this computer.
  # Oracle Linux has the same in firewalld.
  if [ "$user" = ubuntu ]; then inside bash -s <<'IN'
mkdir -p /etc/iptables; cat > /etc/iptables/rules.v4 <<'R'
*filter
:INPUT ACCEPT [0:0]
:FORWARD ACCEPT [0:0]
:OUTPUT ACCEPT [0:0]
:InstanceServices - [0:0]
-A INPUT -m state --state RELATED,ESTABLISHED -j ACCEPT
-A INPUT -p icmp -j ACCEPT
-A INPUT -i lo -j ACCEPT
-A INPUT -p tcp -m state --state NEW -m tcp --dport 22 -j ACCEPT
-A INPUT -p tcp -m state --state NEW -m tcp --dport 7700 -j ACCEPT
-A INPUT -j REJECT --reject-with icmp-host-prohibited
-A FORWARD -j REJECT --reject-with icmp-host-prohibited
-A OUTPUT -d 169.254.0.0/16 -j InstanceServices
-A InstanceServices -d 169.254.169.254/32 -p udp -m udp --dport 53 -j ACCEPT
-A InstanceServices -d 169.254.169.254/32 -p tcp -m tcp --dport 80 -j ACCEPT
-A InstanceServices -d 169.254.0.0/16 -p tcp -m tcp -j REJECT --reject-with tcp-reset
-A InstanceServices -d 169.254.0.0/16 -p udp -m udp -j REJECT --reject-with icmp-port-unreachable
COMMIT
R
iptables-restore -n < /etc/iptables/rules.v4; systemctl try-restart docker
IN
  elif [ "$user" = opc ]; then inside bash -s <<'IN'
for _ in $(seq 40); do firewall-cmd --state >/dev/null 2>&1 && break; sleep 0.5; done
for keep in '' --permanent; do firewall-cmd -q $keep --zone=public --add-port=7700/tcp; done
IN
  fi
}
put() {
  local arch; arch="$(inside uname -m | tr -d '\r')"
  inside rm -rf /etc/systemd/system/praxel-os.service.d/arm.conf /opt/arm
  inside mkdir -p /kit
  docker cp -q "${1:-dist/praxel-os-$arch}" "$vm:/kit/praxel-os-$arch"
  docker cp -q deploy/install.sh "$vm:/kit/install.sh"
  inside env SUDO_USER="$user" bash /kit/install.sh | sed -n '/is running/p'
  answers
}
# The program calls itself to answer a password question. An emulator that the kernel does not know cannot do that, and
# the kernel is shared with everything else on this computer. So once the program runs, a script that starts the emulator
# takes its place on the disk.
arm() {
  [ "$user" = ubuntu ] || { echo "Only the Ubuntu server can run the Arm build" >&2; return 1; }
  docker cp -q "${1:-dist/praxel-os-aarch64}" "$vm:/kit/arm"
  inside bash -s <<'IN'
set -e
mkdir -p /opt/arm/deb && cd /opt/arm
if [ ! -x emulator/praxel-os ]; then
  apt-get update -qq; (cd deb && apt-get download -qq -o APT::Sandbox::User=root qemu-user-static && dpkg-deb -x ./*.deb .)
  mkdir -p emulator; cp deb/usr/bin/qemu-aarch64-static emulator/praxel-os # the tests look for a program of this name
fi
mv /kit/arm real; chmod 755 real
cat > start <<'S'
#!/bin/sh
cd /opt/arm; rm -f praxel-os; cp real praxel-os
( sleep 2; printf '#!/bin/sh\nexec /opt/arm/emulator/praxel-os /opt/arm/real "$@"\n' > next; chmod 755 next; mv -f next praxel-os ) &
exec /opt/arm/emulator/praxel-os /opt/arm/praxel-os
S
chmod 755 start; chown -R "$(systemctl show praxel-os -p User --value)" /opt/arm
mkdir -p /etc/systemd/system/praxel-os.service.d
printf '[Service]\nExecStart=\nExecStart=/opt/arm/start\n' > /etc/systemd/system/praxel-os.service.d/arm.conf
systemctl daemon-reload; systemctl restart praxel-os
IN
  sleep 3; answers
}
first() {
  # A password nobody needs to know. It opens only this disposable server.
  head -c 18 /dev/urandom | base64 | tr '+/' 'ab' > "$secret"
  local code; code="$(inside praxel-os setup-code | tr -d '\r')"
  curl -fs -H 'x-praxel: 1' -H 'content-type: application/json' -d "{\"code\":\"$code\",\"password\":\"$(cat "$secret")\"}" "http://localhost:$port/api/auth/setup" >/dev/null
  inside bash -s < tests/prepare.sh | tail -1
}
case "${1:-}" in
  up) start; inside sh -c 'echo PRAXEL_LISTEN=0.0.0.0:7700 > /etc/praxel-os.env'; put "${2:-}"; first ;;
  put) put "${2:-}" ;;
  arm) arm "${2:-}" ;;
  bare)
    start
    [ -f "$key" ] || ssh-keygen -q -t ed25519 -N '' -C 'opens only the test server' -f "$key"
    inside bash -c "install -d -m 700 -o $user -g $user $home/.ssh; cat > $home/.ssh/authorized_keys; chown $user:$user $home/.ssh/authorized_keys; chmod 600 $home/.ssh/authorized_keys; systemctl start ssh 2>/dev/null || systemctl start sshd" < "$key.pub"
    printf 'powershell -ExecutionPolicy Bypass -File deploy\\to-server.ps1 -Server %s@127.0.0.1 -SshPort %s -Key tests\\.key\n' "$user" "$ssh" ;;
  first) first ;;
  test) shift; PASSWORD="$(cat "$secret")" node tests/e2e.mjs "http://localhost:$port" "$@" ;;
  attack) shift; PASSWORD="$(cat "$secret")" node tests/attack.mjs "http://localhost:$port" "$@" ;;
  fresh) inside systemctl restart praxel-os; answers ;;
  down) docker rm -f "$vm" >/dev/null; docker volume rm -f "$vm-docker" "$vm-images" >/dev/null; rm -f "$secret" ;;
  *) sed -n '2,14p' "$0" ;;
esac
