#!/bin/sh
# Runs release instrumentation only in an emulator. Default fixtures use no live nodes.
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
if [ -z "${OPENGODAI_ANDROID_KEYSTORE:-}" ]; then
  exec "$project_root/scripts/project" android-acceptance "$@"
fi
. "$project_root/scripts/mobile/android_env.sh"
adb_bin="$ANDROID_HOME/platform-tools/adb"
serial=${ANDROID_SERIAL:-emulator-5554}
[ "$("$adb_bin" -s "$serial" shell getprop ro.kernel.qemu | tr -d '\r')" = 1 ] || { echo 'Acceptance requires an isolated emulator.' >&2; exit 1; }
cd "$project_root"
test_dir=src-tauri/gen/android/app/src/androidTest
mkdir -p "$test_dir/java/ai/opengod/freevpn" "$test_dir/assets"
cp native/android/tests/AndroidAcceptanceTest.kt "$test_dir/java/ai/opengod/freevpn/"
cp native/android/tests/assets/qr.png "$test_dir/assets/"
# Isolate instrumentation shrinking from stale target mappings/configuration;
# the release application keeps its normal optimized build configuration.
src-tauri/gen/android/gradlew -p src-tauri/gen/android :app:assembleArm64ReleaseAndroidTest -x :app:rustBuildArm64Release --no-build-cache --no-configuration-cache --max-workers=1 --console=plain
"$adb_bin" -s "$serial" install -r src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk
"$adb_bin" -s "$serial" install -r src-tauri/gen/android/app/build/outputs/apk/androidTest/arm64/release/app-arm64-release-androidTest.apk
class=ai.opengod.freevpn.AndroidAcceptanceTest
case "${1:-fixtures}" in
  signing)
    methods="$class#releaseDistributionCertificate,$class#releaseBuildIdentityAndIPCContract,$class#releasePrivateEngineProcessAndLargeRequestCancellation,$class#releaseCompleteLegalDocuments"
    ;;
  engineering)
    methods="$class#releaseBuildIdentityAndIPCContract,$class#releasePrivateEngineProcessAndLargeRequestCancellation,$class#releaseCompleteLegalDocuments"
    ;;
  isolation)
    # Only this guarded emulator fixture grants the optional notification permission.
    "$adb_bin" -s "$serial" shell pm grant ai.opengod.freevpn android.permission.POST_NOTIFICATIONS
    methods="$class#releasePrivateEngineProcessAndLargeRequestCancellation,$class#releaseEngineDeathClearsConnectionWithoutLosingUi,$class#releaseVpnConsentTunnelStatisticsAndDisconnect"
    ;;
  dns)
    methods="$class#releaseManagedDnsRejectsAdsAtTunnelResolver"
    ;;
  fixtures)
    methods="$class#releaseCoreClipboardConfigPersistenceAndLayout,$class#releaseNoAiSurfacesOrCommands,$class#releaseVpnConsentTunnelStatisticsAndDisconnect,$class#releaseManagedDnsRejectsAdsAtTunnelResolver,$class#releaseSystemFileGalleryQrCameraCancelAndNineLanguages,$class#releaseVisibleImportButtons,$class#releaseHomeMetricsAndCenteredImportFailure,$class#releaseNoBundledTor,$class#releaseDoveIconResources,$class#releasePhoneHierarchyAndNavigation,$class#releaseSemanticPhoneDesign"
    ;;
  backup)
    methods="$class#releaseBackupThroughSystemPicker"
    ;;
  exit)
    methods="$class#releaseFinalExitThroughTheSelectedNode"
    ;;
  subscriptions)
    methods="$class#releaseSubscriptionsUpdateWhileConnected"
    ;;
  silent)
    # Takes up to three minutes: the line is asked once a minute.
    methods="$class#releaseSilentLineIsNamed"
    ;;
  camera-fixture)
    # Launch with -camera-back imagefile:<absolute native/android/tests/assets/camera-feed.png>.
    methods="$class#releaseCameraFramesDecodeThroughVisibleButton"
    ;;
  visual-state)
    methods="$class#releaseNoAiSurfacesOrCommands,$class#releaseHomeMetricsAndCenteredImportFailure,$class#releaseDoveIconResources,$class#releaseVpnConsentTunnelStatisticsAndDisconnect"
    ;;
  navigation)
    methods="$class#releaseSubscriptionBackToConnection"
    ;;
  alignment)
    methods="$class#releaseMacParityControlsFlagsAndAbout,$class#releaseNodeHeaderAndAppUpdates,$class#releasePhoneHierarchyAndNavigation,$class#releaseSubscriptionBackToConnection,$class#releaseSystemBackFollowsPageDraftAndModalNavigation,$class#releaseSemanticPhoneDesign"
    ;;
  parity)
    methods="$class#releaseMacParityControlsFlagsAndAbout"
    ;;
  tls)
    # Reads the certificates of a public site first.
    methods="$class#releaseCertificateCheckStaysOffline"
    ;;
  legal)
    methods="$class#releaseCompleteLegalDocuments"
    ;;
  showcase)
    methods="$class#releaseRepositoryShowcase"
    ;;
  icon)
    methods="$class#releaseDoveIconResources"
    ;;
  akl-iad)
    # Credentials must be supplied separately; they are never packaged in the APK.
    "$adb_bin" -s "$serial" shell test -s /data/local/tmp/ai-free-vpn-nodecheck.json
    methods="$class#releaseOnlyAklAndIadLiveNodeAcceptance"
    ;;
  *) echo 'Usage: android_acceptance.sh [dns|fixtures|visual-state|navigation|alignment|parity|tls|legal|showcase|isolation|icon|backup|exit|subscriptions|silent|camera-fixture|akl-iad]' >&2; exit 1 ;;
esac
result_file=$(mktemp)
trap 'unlink "$result_file"' EXIT HUP INT TERM
"$adb_bin" -s "$serial" shell am instrument -w -e class "$methods" ai.opengod.freevpn.test/androidx.test.runner.AndroidJUnitRunner | tee "$result_file"
# Android's shell can return zero even when JUnit fails.
grep -Eq '^OK \([0-9]+ tests?\)' "$result_file"
if grep -Eq 'FAILURES!!!|INSTRUMENTATION_FAILED|Process crashed' "$result_file"; then exit 1; fi
