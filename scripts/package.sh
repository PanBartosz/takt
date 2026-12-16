#!/usr/bin/env bash
# Package the same binary and service the maintainer runs.
set -euo pipefail
cd "$(dirname "$0")"/..
binary=${1:-target/release/takt}
[[ $(uname -m) == x86_64 && $(uname -s) == Linux ]]
version=$("$binary" --version | cut -d' ' -f2)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
name=takt-v$version-linux-x86_64
mkdir -p target/dist
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
base=$tmp/$name
mkdir -p "$base/bin"
# The Git tree contains only published sources. Never copy a working tree
# with local profiles or ignored patches into the release.
git archive --format=tar HEAD | tar -xf - -C "$base"
test ! -e "$base/integration/herdr/roles.patch"
grep -Fqx "version = \"$version\"" "$base/Cargo.toml"
install -m755 "$binary" "$base/bin/takt"
if strings "$base/bin/takt" | grep -F "$HOME/" >/dev/null; then
    echo 'Refusing to publish a binary containing a build home path. Use scripts/build.sh.' >&2
    exit 1
fi
tar -C "$tmp" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@${SOURCE_DATE_EPOCH:-0}" -czf "target/dist/$name.tar.gz" "$name"
cd target/dist
sha256sum "$name.tar.gz" > SHA256SUMS
cat SHA256SUMS
