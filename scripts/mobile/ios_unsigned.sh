#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
RUSTUP_TOOLCHAIN=$(perl "$project_root/scripts/toolchain.pl")
export RUSTUP_TOOLCHAIN
export DEVELOPER_DIR=${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
cd "$project_root"
test -d src-tauri/gen/apple || cargo-tauri ios init --ci
cp native/ios/host/project.yml src-tauri/gen/apple/project.yml
scripts/native/fetch_libxray.sh apple
# Device-only build does not require a simulator runtime or signing identity.
perl scripts/build_ui.pl
cargo build --locked -p ai-free-vpn --target aarch64-apple-ios --release
mkdir -p src-tauri/gen/apple/Externals/arm64/release
cp target/aarch64-apple-ios/release/libai_free_vpn_lib.a src-tauri/gen/apple/Externals/arm64/release/libapp.a
ditto dist src-tauri/gen/apple/assets
xcodegen generate --spec src-tauri/gen/apple/project.yml
exec xcrun xcodebuild -project src-tauri/gen/apple/ai-free-vpn.xcodeproj \
  -scheme ai-free-vpn_iOS -configuration release -sdk iphoneos \
  -destination 'generic/platform=iOS' -derivedDataPath native/build/ios-host \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO AI_FREEVPN_PREBUILT_IOS=1 build
