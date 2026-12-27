#!/bin/sh
# Builds dist/chili-shell-VERSION.pkg.tar.zst from the last commit. Needs base-devel, rust and rsync.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
# Kept between builds, so that only what has changed is compiled again.
work=$root/target/package
fresh=$(mktemp -d)
trap 'rm -rf "$fresh"' EXIT

mkdir -p "$work/src/chili-shell"
exec 9>"$work/lock"
if ! flock -n 9; then
    echo "release.sh is already running" >&2
    exit 1
fi

git -C "$root" archive HEAD | tar -x -C "$fresh"
# By contents and with the time of now for what differs: cargo compares times, and a commit
# can be older than the last build.
rsync -rlpc --delete --exclude=/target "$fresh/" "$work/src/chili-shell/"
# The same recipe as for the development package, with a fixed version and source.
sed -e 's/^pkgname=.*/pkgname=chili-shell/' \
    -e "s/^pkgver=.*/pkgver=$version/" \
    -e 's/^makedepends=.*/makedepends=(cargo clang ffmpeg shaderc)/' \
    -e '/^provides=/d' \
    -e 's/^conflicts=.*/conflicts=(chili-shell-git)/' \
    -e 's/^source=.*/source=()/' \
    -e 's/^sha256sums=.*/sha256sums=()/' \
    -e '/^pkgver() {/,/^}/d' \
    "$root/packaging/PKGBUILD" > "$work/PKGBUILD"
echo 'options=(!debug)' >> "$work/PKGBUILD"

mkdir -p "$root/dist"
cd "$work"
# Programs that the package only needs to run are not needed to build it.
BUILDDIR= PKGDEST="$root/dist" makepkg --force --nodeps
