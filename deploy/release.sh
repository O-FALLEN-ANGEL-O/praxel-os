#!/usr/bin/env bash
# Puts a release into dist/: both programs, the installer that belongs to exactly them, and their checksums.
#   bash deploy/release.sh OWNER/praxel-os            builds the programs first
#   bash deploy/release.sh OWNER/praxel-os --packed   takes the ones already in dist/
# Instead of OWNER/praxel-os it takes the https address of a folder, for whoever keeps the files elsewhere.
set -euo pipefail
cd "$(dirname "$0")/.."
dist="${DIST:-dist}" where="${1:-}"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)"
case "$where" in
  https://* | http://*) from="${where%/}" line="${where%/}/install.sh" ;;
  */*/* | /* | */ | -* | *[!A-Za-z0-9._/-]*) where='' ;;
  */*) from="https://github.com/$where/releases/download/v$version" line="https://github.com/$where/releases/latest/download/install.sh" ;;
  *) where='' ;;
esac
[ -n "$where" ] || { sed -n '2,5p' "$0" >&2; exit 1; }
mkdir -p "$dist"

if [ "${2:-}" != --packed ]; then
  # The programs should not tell where, or by whom, they were built.
  export PRAXEL_INSTALLER="$line" # Settings, About shows how to get a newer version
  export RUSTFLAGS="--remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/praxel-os"
  for a in x86_64 aarch64; do
    cargo build --release --locked --target "$a-unknown-linux-musl"
    cp "${CARGO_TARGET_DIR:-target}/$a-unknown-linux-musl/release/praxel-os" "$dist/praxel-os-$a"
  done
fi

for a in x86_64 aarch64; do
  # Not one that was built before the version changed.
  grep -aqF "praxel-os $version" "$dist/praxel-os-$a" || { echo "$dist/praxel-os-$a is not version $version. Build it again." >&2; exit 1; }
  case "$where" in http*) ;; *) grep -aqF "$line" "$dist/praxel-os-$a" || echo "$dist/praxel-os-$a was not built by this script for $where, so its Settings, About cannot show how to update." >&2 ;; esac
done
command -v sha256sum >/dev/null || sha256sum() { shasum -a 256 "$@"; } # a Mac
sum() { sha256sum "$dist/praxel-os-$1" | cut -d' ' -f1; }
empty="version='' from='' sum_x86_64='' sum_aarch64=''"
full="version='$version' from='$from' sum_x86_64='$(sum x86_64)' sum_aarch64='$(sum aarch64)'"
example=https://github.com/O-FALLEN-ANGEL-O/praxel-os/releases/latest/download/install.sh
script="$(cat deploy/install.sh; echo .)"
case "$script" in *"$empty"*"$example"* | *"$example"*"$empty"*) ;; *) echo "deploy/install.sh has changed, and this script no longer finds what to fill in" >&2; exit 1 ;; esac
# Not ${script/.../...}: the bash of a Mac would keep the quotes in it.
put() { script="${script%%"$1"*}$2${script#*"$1"}"; }
put "$empty" "$full"; put "$example" "$line"
printf '%s' "${script%.}" >"$dist/install.sh"
bash -n "$dist/install.sh"
(cd "$dist" && sha256sum install.sh praxel-os-x86_64 praxel-os-aarch64 | sed 's/ \*/  /' >SHA256SUMS)
echo "PraxelOS $version is in $dist. Its installer looks for the programs at $from"
