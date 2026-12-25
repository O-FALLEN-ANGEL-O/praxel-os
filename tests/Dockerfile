# The disposable server that tests/server.sh starts: Ubuntu 24.04 with systemd, as on Oracle Cloud.
FROM ubuntu:24.04
RUN apt-get update -q && DEBIAN_FRONTEND=noninteractive apt-get install -yq --no-install-recommends \
      systemd systemd-sysv dbus sudo iptables iptables-persistent iproute2 openssh-server openssh-client cron curl ca-certificates \
      docker.io docker-compose-v2 zip unzip git tmux openssl tzdata \
 && { id ubuntu >/dev/null 2>&1 || useradd -m -s /bin/bash ubuntu; } \
 && echo 'ubuntu ALL=(ALL) NOPASSWD:ALL' > /etc/sudoers.d/ubuntu
STOPSIGNAL SIGRTMIN+3
CMD ["/sbin/init"]
