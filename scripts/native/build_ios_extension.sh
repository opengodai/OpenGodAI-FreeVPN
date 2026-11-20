#!/bin/sh
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"
SDK=${1:-iphoneos}
PROVIDER_ID=${2:-ai.freevpn.app.PacketTunnel}
case "$SDK" in iphoneos|iphonesimulator) ;; *) echo 'Expected iphoneos or iphonesimulator' >&2; exit 2 ;; esac
test -d "$ROOT/native/vendor/libxray-apple-cgo/libxray-apple-cgo/LibXray.xcframework" || "$ROOT/scripts/native/fetch_libxray.sh" apple
xcrun xcodebuild -project "$ROOT/native/ios/PacketTunnel.xcodeproj" \
    -target PacketTunnel -configuration Release -sdk "$SDK" \
    ARCHS=arm64 ONLY_ACTIVE_ARCH=YES CODE_SIGNING_ALLOWED=NO \
    PRODUCT_BUNDLE_IDENTIFIER="$PROVIDER_ID" \
    SYMROOT="$ROOT/native/build/ios/products" OBJROOT="$ROOT/native/build/ios/intermediates" build
printf '\nUnsigned extension: %s/native/build/ios/products/Release-%s/PacketTunnel.appex\n' "$ROOT" "$SDK"
printf 'Embed in the host iOS app and sign app plus extension with matching Network Extension provisioning.\n'
