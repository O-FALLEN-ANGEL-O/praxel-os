# PraxelOS as a single image. Build it from the folder that holds dist/:
#   docker build -f deploy/Dockerfile -t praxel-os .
# How to run it, and what this way cannot do, is in docs/docker.md.
FROM alpine:3.22
RUN apk add --no-cache bash ca-certificates curl docker-cli docker-cli-compose git openssh-client openssl procps-ng tar tmux tzdata unzip
COPY dist/praxel-os-* /tmp/
RUN mv "/tmp/praxel-os-$(uname -m)" /usr/local/bin/praxel-os && chmod 755 /usr/local/bin/praxel-os && rm -f /tmp/praxel-os-* && praxel-os --version
ENV SHELL=/bin/bash HOME=/root PRAXEL_DATA=/var/lib/praxel-os
HEALTHCHECK --interval=60s --timeout=5s CMD curl -fs -o /dev/null http://${PRAXEL_LISTEN:-127.0.0.1:7700}/ || exit 1
CMD ["praxel-os"]
