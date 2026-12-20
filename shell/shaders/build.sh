#!/usr/bin/env bash
# Compiles the shaders. Run it after a change of any of them.
set -euo pipefail
cd "$(dirname "$0")"
qsb=${QSB:-/usr/lib/qt6/bin/qsb}
for shader in ${@:-*.frag *.vert}; do
    "$qsb" --glsl "300 es,120,150" --hlsl 50 --msl 12 -o "$shader.qsb" "$shader"
done
