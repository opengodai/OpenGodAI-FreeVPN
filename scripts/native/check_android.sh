#!/bin/sh
# Compile the real Kotlin bridges against official Tauri and libXray APIs.
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
: "${JAVA_HOME:?Set JAVA_HOME to a supported JDK (verified with Temurin 27)}"
: "${ANDROID_HOME:?Set ANDROID_HOME to an Android SDK containing platform 36}"
gradle_command=${GRADLE_COMMAND:-gradle}
check_dir="$project_root/native/build/android"
tauri_root=${TAURI_SOURCE_DIR:-$project_root/native/vendor/tauri}
if [ ! -d "$tauri_root/.git" ]; then
  git clone --filter=blob:none --depth 1 --branch tauri-v2.13.1 https://github.com/tauri-apps/tauri.git "$tauri_root"
fi
[ "$(git -C "$tauri_root" rev-parse HEAD)" = e8a798648533627cda58889c09ec970a47e56dc8 ] || {
  echo 'Unexpected Tauri source revision' >&2; exit 1;
}
"$project_root/scripts/native/fetch_libxray.sh" android
mkdir -p "$check_dir"
# Paths are passed as environment values, not evaluated as Gradle source.
export AI_FREEVPN_ROOT="$project_root" AI_FREEVPN_TAURI="$tauri_root"
cat > "$check_dir/settings.gradle.kts" <<'GRADLE'
pluginManagement { repositories { google(); mavenCentral(); gradlePluginPortal() } }
dependencyResolutionManagement { repositories { google(); mavenCentral() } }
rootProject.name = "AI-Free-VPN-Native-Compile"
include(":vpn", ":tauri-android")
project(":vpn").projectDir = file(System.getenv("AI_FREEVPN_ROOT") + "/plugins/vpn/android")
project(":tauri-android").projectDir = file(System.getenv("AI_FREEVPN_TAURI") + "/crates/tauri/mobile/android")
GRADLE
cat > "$check_dir/build.gradle.kts" <<'GRADLE'
plugins {
    id("com.android.library") version "9.5.1" apply false
    id("org.jetbrains.kotlin.android") version "2.4.21" apply false
}
GRADLE
cat > "$check_dir/gradle.properties" <<'PROPERTIES'
android.useAndroidX=true
# Official Tauri 2.13.1 applies the standalone Kotlin plugin and legacy Android DSL.
android.builtInKotlin=false
android.newDsl=false
org.gradle.jvmargs=-Xmx3g
PROPERTIES
"$gradle_command" -p "$check_dir" :vpn:compileDebugKotlin --no-daemon --console=plain
