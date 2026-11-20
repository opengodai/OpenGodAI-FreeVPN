#!/bin/sh
set -eu

# Official XTLS release assets, pinned to GitHub's published SHA-256 digests.
# Build/runtime code does not depend on Python, Node, or an unofficial VPN binary.
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
DEST="$ROOT/native/vendor"
mkdir -p "$DEST"

fetch() {
    name=$1
    digest=$2
    archive="$DEST/$name.zip"
    if ! [ -f "$archive" ] || ! printf '%s  %s\n' "$digest" "$archive" | shasum -a 256 -c - >/dev/null 2>&1; then
        curl --fail --location --retry 3 --proto '=https' \
            "https://github.com/XTLS/libXray/releases/download/v26.11.9/$name.zip" \
            --output "$archive.partial"
        printf '%s  %s\n' "$digest" "$archive.partial" | shasum -a 256 -c -
        mv "$archive.partial" "$archive"
    fi
    mkdir -p "$DEST/$name"
    unzip -q -o "$archive" -d "$DEST/$name"
    printf 'Verified %s\n' "$name"
}

case "${1:-mobile}" in
    android) fetch libxray-android 1b1aa12124a7112af983a6cea74c77f27aadc6b650acf3c5a57019619ba9fa48 ;;
    apple) fetch libxray-apple-cgo 7c58346709f1856782a48d8f9926fb815c8ad1bbaf9e5d9dec4ee0cd1f41ed6f ;;
    mobile)
        "$0" android
        "$0" apple
        ;;
    linux-arm64) fetch libxray-linux-arm64 d07a84198dabceb63e91f8e3ac9fe137d259edcb2460717c0e953db9bb554d1d ;;
    linux-x64) fetch libxray-linux-x64 c9ef50234579c8bd7120e50428494c15bc760a45b87c6d60538636ecf7aa12c3 ;;
    windows-arm64) fetch libxray-windows-arm64 4c2f0ea43084eed4a0c92bd39928721600bd22460661b2760c91ba13413a0199 ;;
    windows-x64) fetch libxray-windows-x64 666a1af3dcf8079d545b583c41efe60b25bcd689a8317042cfd748a42b34071e ;;
    *) printf 'Usage: %s [mobile|android|apple|linux-arm64|linux-x64|windows-arm64|windows-x64]\n' "$0" >&2; exit 2 ;;
esac
