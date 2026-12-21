#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
: "${CONVEX_URL:?Missing production endpoint}" "${RUNNER_TEMP:?}" "${GITHUB_RUN_NUMBER:?}"
[[ "$CONVEX_URL" =~ ^https://[a-z0-9-]+\.convex\.cloud$ && "$GITHUB_RUN_NUMBER" =~ ^[1-9][0-9]*$ ]]
if grep -Fxq "CONVEX_URL=$CONVEX_URL" client/dev.env; then
  echo "Refusing to release against development" >&2
  exit 1
fi

version="${VERSION:?Missing version}"
out="$PWD/.artifacts/release"
mkdir -p "$out"
case "${1:-}" in
  linux)
    tools=$(mktemp -d "$RUNNER_TEMP/appimage.XXXXXX")
    trap 'rm -rf "$tools"' EXIT
    (
      cd "$tools"
      curl --retry 3 -fsSL -H 'Accept: application/octet-stream' https://api.github.com/repos/AppImage/appimagetool/releases/assets/715388534 -o tool
      curl --retry 3 -fsSL -H 'Accept: application/octet-stream' https://api.github.com/repos/AppImage/type2-runtime/releases/assets/657374641 -o runtime
      sha256sum -c <<'SUMS'
e8c1169c4af66c3184d7ee110713d4be04befe671fa358e2c1591ee840553b03  tool
617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  runtime
SUMS
      cat > appimagetool <<'WRAPPER'
#!/usr/bin/env bash
dir=$(dirname "$0")
exec "$dir/tool" --appimage-extract-and-run --runtime-file "$dir/runtime" "$@"
WRAPPER
      chmod +x tool appimagetool
    )
    cd client
    PATH="$tools:$PATH" ARCH=x86_64 rune bundle -p atelier-desktop --name Atelier --id dev.atelier.app \
      --version "$version" --icon apps/desktop/atelier.svg --format deb,appimage --out-dir "$tools/bundle"
    cp "$tools"/bundle/*.AppImage "$out/Atelier-$version-x86_64.AppImage"
    cp "$tools"/bundle/*.deb "$out/atelier_${version}_amd64.deb"
    ;;
  android)
    : "${ANDROID_KEYSTORE_BASE64:?}" "${ANDROID_CERT_SHA256:?}" "${RUNE_ANDROID_STORE_PASS:?}"
    umask 077
    work=$(mktemp -d "$RUNNER_TEMP/android.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    export RUNE_ANDROID_KEYSTORE="$work/release.p12" RUNE_ANDROID_KEY_ALIAS=atelier
    printf %s "$ANDROID_KEYSTORE_BASE64" | base64 -d > "$RUNE_ANDROID_KEYSTORE"
    unset ANDROID_KEYSTORE_BASE64
    cd client/apps/android
    sed -e "s/android:versionCode=\"[^\"]*\"/android:versionCode=\"$((GITHUB_RUN_NUMBER + 1))\"/" \
        -e "s/android:versionName=\"[^\"]*\"/android:versionName=\"$version\"/" \
        AndroidManifest.xml > "$work/AndroidManifest.xml"
    rune android build --release --abi arm64-v8a --compile-sdk 35 --android-manifest "$work/AndroidManifest.xml"
    apk=../../target/android/atelier-android/atelier-android-arm64-v8a.apk
    sdk="$ANDROID_HOME/build-tools/35.0.0"
    cert=$("$sdk/apksigner" verify --print-certs "$apk" | awk '/^Signer #1 certificate SHA-256 digest:/ {print $NF}')
    [[ "$cert" == "$ANDROID_CERT_SHA256" ]]
    "$sdk/aapt" dump badging "$apk" | grep -F "versionCode='$((GITHUB_RUN_NUMBER + 1))' versionName='$version'"
    cp "$apk" "$out/Atelier-$version-arm64.apk"
    ;;
  *) echo "Expected linux or android" >&2; exit 2 ;;
esac
