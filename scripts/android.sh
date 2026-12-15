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

cd "$(dirname "$0")/../client/apps/android"
if [ "${1:-}" = build ]; then
  exec rune android build --abi arm64-v8a
fi
# The phone reaches the server on this computer through the USB cable.
adb reverse tcp:4319 tcp:4319
exec rune android run --abi arm64-v8a
