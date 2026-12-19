#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p out
profile=$(mktemp -d)
trap 'rm -rf "$profile"' EXIT
for scene in laptop control tablet portrait lock; do
    size=1920,1080
    [ "$scene" = portrait ] && size=1080,1920
    google-chrome-stable --headless=new --user-data-dir="$profile" --hide-scrollbars --allow-file-access-from-files \
        --window-size="$size" --virtual-time-budget=3000 --screenshot="$PWD/out/$scene.png" "file://$PWD/index.html#$scene" 2>/dev/null
done
