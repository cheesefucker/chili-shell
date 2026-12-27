#!/bin/sh
# Builds dist/chili-link-VERSION.apk with nothing but the Android SDK and a JDK 17. With --debug it is
# for the emulator: it does without Tailscale there.
#
# The key is made at the first build and is not in the repository. Keep it: an app that is signed
# with another one is not an update.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(dirname "$here")
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
[ -d "$sdk" ] || sdk=$HOME/.local/share/android-sdk
if [ -z "${JAVA_HOME:-}" ] && [ -d /usr/lib/jvm/java-17-openjdk ]; then
    JAVA_HOME=/usr/lib/jvm/java-17-openjdk
fi
if [ -n "${JAVA_HOME:-}" ]; then
    export JAVA_HOME PATH="$JAVA_HOME/bin:$PATH"
fi
tools=$(ls -d "$sdk"/build-tools/* | sort -V | tail -1)
platform=$(ls -d "$sdk"/platforms/android-* | sort -V | tail -1)/android.jar
key=${CHILI_LINK_KEY:-${XDG_DATA_HOME:-$HOME/.local/share}/chili-link/key.jks}
version=$(grep -m1 '^version' "$root/Cargo.toml" | cut -d'"' -f2)
code=$(echo "$version" | awk -F'[.-]' '{ print $1 * 10000 + $2 * 100 + $3 }')

debug=
out=$root/dist/chili-link-$version.apk
if [ "${1:-}" = --debug ]; then
    debug=--debug-mode
    out=$root/target/android/chili-link-debug.apk
    # Not the key of the app: that one is on one computer only.
    key=$root/target/android/debug.jks
fi

work=$root/target/android/build
rm -rf "$work"
mkdir -p "$work/assets" "$work/gen" "$work/classes" "$root/dist"
cp "$root/fonts/ChiliMono.ttf" "$root/fonts/ChiliIcons.ttf" "$work/assets"

"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
"$tools/aapt2" link $debug -I "$platform" --manifest "$here/AndroidManifest.xml" --java "$work/gen" -A "$work/assets" \
    --min-sdk-version 31 --target-sdk-version 35 --version-code "$code" --version-name "$version" \
    -o "$work/bare.apk" "$work/res.zip"
find "$here/src" "$work/gen" -name '*.java' > "$work/sources"
javac --release 17 -Xlint:all,-serial,-options -encoding UTF-8 -classpath "$platform" -d "$work/classes" "@$work/sources"
find "$work/classes" -name '*.class' > "$work/compiled"
"$tools/d8" --release --min-api 31 --lib "$platform" --output "$work" "@$work/compiled"
(cd "$work" && zip -q bare.apk classes.dex)
"$tools/zipalign" -f 4 "$work/bare.apk" "$work/even.apk"

if [ ! -f "$key" ]; then
    (umask 077 && mkdir -p "$(dirname "$key")" && head -c 24 /dev/urandom | base64 > "$key.password")
    keytool -genkeypair -keystore "$key" -storepass:file "$key.password" -alias link -keyalg RSA -keysize 3072 \
        -validity 20000 -dname "CN=Chili Link" 2>/dev/null
    chmod 600 "$key"
fi
"$tools/apksigner" sign --ks "$key" --ks-pass "file:$key.password" --ks-key-alias link --out "$out" "$work/even.apk"
rm -f "$out.idsig"
echo "$out"
