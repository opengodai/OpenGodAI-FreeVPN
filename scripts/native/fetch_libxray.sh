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
            "https://github.com/XTLS/libXray/releases/download/v26.12.22/$name.zip" \
            --output "$archive.partial"
        printf '%s  %s\n' "$digest" "$archive.partial" | shasum -a 256 -c -
        mv "$archive.partial" "$archive"
    fi
    mkdir -p "$DEST/$name"
    unzip -q -o "$archive" -d "$DEST/$name"
    printf 'Verified %s\n' "$name"
}

case "${1:-mobile}" in
    android) fetch libxray-android 7625550ef0fae72b5687caf4966bb85341fd0f040c70b51d1e3aadbaac300c00 ;;
    apple) fetch libxray-apple-cgo ad08b4efd2f47db48256fb65e0efa2d5b70ebfe6072cfc0f5273320d760c5de2 ;;
    mobile)
        "$0" android
        "$0" apple
        ;;
    linux-arm64) fetch libxray-linux-arm64 35b9fbd9c17c43d49ebd4b83d5fb96dee3a88798e521245baf89df054159ec52 ;;
    linux-x64) fetch libxray-linux-x64 6a949bde8bcfa882574c83b986a9a13bde23b1f48cad94045b62e6accfb0dea1 ;;
    windows-arm64) fetch libxray-windows-arm64 7e666d2cbc3d110c89e6f7cd3a81b8fed7c7bfead88ef83e7c35eed613d09bd4 ;;
    windows-x64) fetch libxray-windows-x64 67f8c14f3b6603e8fb592883f47fc1c4435f994fa5ffd13fa160d9967c693d11 ;;
    *) printf 'Usage: %s [mobile|android|apple|linux-arm64|linux-x64|windows-arm64|windows-x64]\n' "$0" >&2; exit 2 ;;
esac
