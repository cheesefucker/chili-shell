#!/bin/sh
# Builds dist/chili-shell-VERSION.pkg.tar.zst from the last commit. Needs base-devel and rust.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

git -C "$root" archive --prefix=chili-shell/ -o "$work/chili-shell.tar.gz" HEAD
# The same recipe as for the development package, with a fixed version and source.
sed -e 's/^pkgname=.*/pkgname=chili-shell/' \
    -e "s/^pkgver=.*/pkgver=$version/" \
    -e 's/^makedepends=.*/makedepends=(cargo shaderc)/' \
    -e '/^provides=/d' \
    -e 's/^conflicts=.*/conflicts=(chili-shell-git)/' \
    -e 's/^source=.*/source=(chili-shell.tar.gz)/' \
    -e '/^pkgver() {/,/^}/d' \
    "$root/packaging/PKGBUILD" > "$work/PKGBUILD"
echo 'options=(!debug)' >> "$work/PKGBUILD"

mkdir -p "$root/dist"
cd "$work"
# Programs that the package only needs to run are not needed to build it.
PKGDEST="$root/dist" makepkg --force --nodeps
