#!/usr/bin/env bash
# Build and run Atelier on a connected Android phone (USB debugging on).
#   bun run android          install and launch on the phone
#   bun run android build    only build the APK
set -euo pipefail

export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
# rune looks for the Kotlin standard library next to kotlinc, which mise's shim hides.
if command -v mise >/dev/null; then
  export KOTLIN_HOME="${KOTLIN_HOME:-$(mise where kotlin)/kotlinc}"
  export JAVA_HOME="${JAVA_HOME:-$(mise where java)}"
fi

: "${CONVEX_URL:?Set CONVEX_URL}"
cd "$(dirname "$0")/../client/apps/android"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
sed -e 's/dev\.atelier\.app/dev.atelier.app.dev/g' -e 's/android:label="Atelier"/android:label="Atelier Dev"/' \
  AndroidManifest.xml > "$work/AndroidManifest.xml"
command=run
if [ "${1:-}" = build ]; then command=build; fi
rune android "$command" --abi arm64-v8a --android-manifest "$work/AndroidManifest.xml"
