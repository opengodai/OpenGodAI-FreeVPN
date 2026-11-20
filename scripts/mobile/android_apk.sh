#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
RUSTUP_TOOLCHAIN=$(perl "$project_root/scripts/toolchain.pl")
export RUSTUP_TOOLCHAIN
export JAVA_HOME=${JAVA_HOME:-/private/tmp/ai-free-vpn-android-toolchain/jdk-27.0.1.0.2+1/Contents/Home}
export ANDROID_HOME=${ANDROID_HOME:-/private/tmp/ai-free-vpn-android-toolchain/sdk}
export NDK_HOME=${NDK_HOME:-$ANDROID_HOME/ndk/30.0.16248370}
export PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$PATH"
cd "$project_root"
perl scripts/build_ui.pl
if [ ! -d src-tauri/gen/android ]; then
  mkdir -p src-tauri/gen/android
  ditto native/templates/android src-tauri/gen/android
fi
perl scripts/check_brand.pl
scripts/native/fetch_libxray.sh android
mkdir -p src-tauri/gen/android/app/src/main/assets/xray
cp artifacts/core/geoip.dat artifacts/core/geosite.dat src-tauri/gen/android/app/src/main/assets/xray/
cp crates/ui/src/translations.json src-tauri/gen/android/app/src/main/assets/i18n.json
# Preserve distribution licenses inside the APK as well as beside the release.
mkdir -p src-tauri/gen/android/app/src/main/assets/legal
cp LICENSE NOTICE COPYRIGHT AUTHORS.md TERMS.md PRIVACY.md SECURITY.md src-tauri/gen/android/app/src/main/assets/legal/
ditto legal src-tauri/gen/android/app/src/main/assets/legal/notices
ditto native/licenses src-tauri/gen/android/app/src/main/assets/legal/native
cp design/geography/NOTICE.txt src-tauri/gen/android/app/src/main/assets/legal/geography-NOTICE.txt
# Only data belongs in the mobile package; libXray supplies its native core.
rm -f src-tauri/gen/android/app/src/main/assets/xray/xray src-tauri/gen/android/app/src/main/assets/xray/xray.exe
exec cargo-tauri android build --target aarch64 --apk --split-per-abi --ci -- --locked
