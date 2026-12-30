#!/usr/bin/env bash
# Добавляет classes.dex (Java-приёмник результата установки) в APK, выравнивает
# и подписывает релизным ключом.
#
# Использование: package_apk.sh <raw.apk> <java-src-dir> <out.apk>
set -euo pipefail

RAW="$1"
JAVA_DIR="$2"
OUT="$3"

: "${ANDROID_HOME:?ANDROID_HOME не задан}"
BUILD_TOOLS="$ANDROID_HOME/build-tools/${BUILD_TOOLS_VERSION:-35.0.0}"
PLATFORM_JAR="$ANDROID_HOME/platforms/android-${ANDROID_PLATFORM_VERSION:-35}/android.jar"
KEYSTORE="${GITHUB_WORKSPACE:-$(pwd)}/keystore/release.p12"
KS_PASS="${KEYSTORE_PASSWORD:-wingerdash}"

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/classes" "$WORK/dex" "$WORK/apk"

echo "== javac =="
# shellcheck disable=SC2046
javac -source 8 -target 8 -Xlint:-options -encoding UTF-8 \
  -classpath "$PLATFORM_JAR" -d "$WORK/classes" \
  $(find "$JAVA_DIR" -name '*.java')

echo "== d8 =="
# shellcheck disable=SC2046
"$BUILD_TOOLS/d8" --lib "$PLATFORM_JAR" --min-api 30 \
  --output "$WORK/dex" $(find "$WORK/classes" -name '*.class')

echo "== patch manifest (hasCode=true) =="
python3 "$(dirname "$0")/patch_manifest.py" "$RAW" "$WORK/apk"

echo "== add classes.dex + manifest =="
cp "$RAW" "$WORK/apk/app.apk"
(cd "$WORK/dex" && zip -q "$WORK/apk/app.apk" classes.dex)
(cd "$WORK/apk" && zip -q "$WORK/apk/app.apk" AndroidManifest.xml)

echo "== zipalign =="
# 16-КиБ выравнивание .so (Android 15+) и 4-байтное выравнивание остальных записей.
"$BUILD_TOOLS/zipalign" -f -P 16 4 "$WORK/apk/app.apk" "$WORK/apk/app-aligned.apk"

echo "== apksigner =="
"$BUILD_TOOLS/apksigner" sign \
  --ks "$KEYSTORE" --ks-key-alias wingerdash \
  --ks-pass "pass:${KS_PASS}" --key-pass "pass:${KS_PASS}" \
  --out "$OUT" "$WORK/apk/app-aligned.apk"

"$BUILD_TOOLS/apksigner" verify --print-certs "$OUT" | head -n 6
ls -lh "$OUT"
