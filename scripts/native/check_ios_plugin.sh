#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
export DEVELOPER_DIR=${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}
tauri_root=${TAURI_SOURCE_DIR:-$project_root/native/vendor/tauri}
if [ ! -d "$tauri_root/.git" ]; then
  git clone --filter=blob:none --depth 1 --branch tauri-v2.13.1 https://github.com/tauri-apps/tauri.git "$tauri_root"
fi
[ "$(git -C "$tauri_root" rev-parse HEAD)" = e8a798648533627cda58889c09ec970a47e56dc8 ] || exit 1
mkdir -p "$project_root/plugins/vpn/.tauri"
ln -sfn "$tauri_root/crates/tauri/mobile/ios-api" "$project_root/plugins/vpn/.tauri/tauri-api"
xcrun swift build --package-path "$project_root/plugins/vpn/ios" --triple arm64-apple-ios15.0 \
  --sdk "$(xcrun --sdk iphoneos --show-sdk-path)" -c release
