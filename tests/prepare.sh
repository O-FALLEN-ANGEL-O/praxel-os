#!/usr/bin/env bash
# Run once with sudo on the disposable test server, before the groups that need another user, a project or a database.
set -e
id tester >/dev/null 2>&1 || useradd -m -s /bin/bash tester
echo 'tester:only-for-tests' | chpasswd
u="$(id -nu 1000 2>/dev/null || echo root)"; [ "$u" != tester ] || u=root # Debian's test server has only root
command -v crontab >/dev/null || DEBIAN_FRONTEND=noninteractive apt-get install -yq cron >/dev/null 2>&1 # nor does it have cron
runuser -u "$u" -- bash -c '
  set -e; rm -rf ~/demo.git ~/demo; git init -q --bare -b main ~/demo.git; git init -q -b main ~/demo; cd ~/demo
  git config user.email test@example.com; git config user.name Test
  printf "FROM nginx:alpine\nRUN echo version-one > /usr/share/nginx/html/index.html\n" > Dockerfile
  git add .; git commit -qm one; git push -q ~/demo.git main'
docker rm -f e2e-db >/dev/null 2>&1 || true
docker run -d --name e2e-db -e POSTGRES_PASSWORD=x postgres:17-alpine >/dev/null
# Its first start takes a while. Only the finished database listens on the network.
for _ in $(seq 240); do docker exec e2e-db pg_isready -q -h 127.0.0.1 && break; sleep 0.5; done
echo ready
