#!/bin/sh
# Destructive only to this explicitly selected, isolated emulator fixture.
set -eu
test "${OPENGODAI_ANDROID_STORAGE_FIXTURE:-}" = isolated || {
  echo 'Set OPENGODAI_ANDROID_STORAGE_FIXTURE=isolated for the dedicated test emulator.' >&2
  exit 2
}
test "$#" = 3 || { echo 'Usage: android_storage_acceptance.sh SERIAL OLD_APK NEW_APK' >&2; exit 2; }
serial=$1
old_apk=$2
new_apk=$3
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
adb_bin=${ADB:-${ANDROID_HOME:?Set ANDROID_HOME}/platform-tools/adb}
test "$("$adb_bin" -s "$serial" shell getprop ro.kernel.qemu | tr -d '\r')" = 1
"$adb_bin" -s "$serial" emu avd name | tr -d '\r' | grep -Fx AI_Free_VPN_Android17_ARM64 >/dev/null
test -f "$old_apk"
test -f "$new_apk"
test_apk="$project_root/src-tauri/gen/android/app/build/outputs/apk/androidTest/arm64/release/app-arm64-release-androidTest.apk"
test -f "$test_apk"
run_case() {
  output=$("$adb_bin" -s "$serial" shell am instrument -w -r -e class "ai.opengod.freevpn.AndroidAcceptanceTest#$1" ai.opengod.freevpn.test/androidx.test.runner.AndroidJUnitRunner)
  printf '%s\n' "$output"
  printf '%s\n' "$output" | tr -d '\r' | grep -Fx 'OK (1 test)' >/dev/null
}
# The fixture already clears app data below; reinstall first so repeated runs do
# not depend on whether Android permits a version-code downgrade on this AVD.
if "$adb_bin" -s "$serial" shell pm path ai.opengod.freevpn | grep -q '^package:'; then
  "$adb_bin" -s "$serial" uninstall ai.opengod.freevpn
fi
"$adb_bin" -s "$serial" install -r "$old_apk"
"$adb_bin" -s "$serial" shell pm clear ai.opengod.freevpn
"$adb_bin" -s "$serial" install -r "$test_apk"
run_case releaseSeedCredentialUpgradeFixture
"$adb_bin" -s "$serial" shell am force-stop ai.opengod.freevpn
"$adb_bin" -s "$serial" install -r "$new_apk"
run_case releaseVerifyCredentialUpgradeAndCapabilities
"$adb_bin" -s "$serial" shell am force-stop ai.opengod.freevpn
run_case releaseVerifyCredentialUpgradeAndCapabilities
