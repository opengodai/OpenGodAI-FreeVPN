#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
RUSTUP_TOOLCHAIN=$(perl "$project_root/scripts/toolchain.pl")
export RUSTUP_TOOLCHAIN
case "${1:-x64}" in
  x64) label=x64; upstream_arch=amd64; target=x86_64-pc-windows-msvc ;;
  arm64) label=arm64; upstream_arch=arm64; target=aarch64-pc-windows-msvc ;;
  *) echo 'Usage: build_windows.sh [x64|arm64]' >&2; exit 2 ;;
esac
cd "$project_root"
if [ ! -f "artifacts/windows-$label/core/xray.exe" ]; then
  echo "Missing prepared Windows core; prepare the pinned source-built core first" >&2
  exit 1
fi
perl scripts/build_ui.pl
# Existing approved icons are shared by Windows architectures. Do not regenerate Mac assets.
perl scripts/check_brand.pl
config="src-tauri/tauri.windows-$label.conf.json"
formal_config=
core_backup=
cleanup() {
  if [ -n "$core_backup" ]; then cp "$core_backup" "artifacts/windows-$label/core/xray.exe"; rm -f "$core_backup"; fi
  if [ -n "$formal_config" ]; then rm -f "$formal_config"; fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' HUP TERM
set -- build --target "$target" --config "$config" --bundles nsis --ci
if [ "${OPENGODAI_BUILD_PROFILE:-development}" = formal ]; then
  : "${OPENGODAI_WINDOWS_CERT_SHA1:?Formal signing certificate required}"
  : "${OPENGODAI_WINDOWS_TIMESTAMP_URL:?Formal timestamp server required}"
  core_path="artifacts/windows-$label/core/xray.exe"
  native_arch=x86_64
  if [ "$label" = arm64 ]; then native_arch=aarch64; fi
  perl scripts/release/approved_core.pl verify windows "$native_arch" "$core_path"
  core_backup=$(mktemp)
  cp "$core_path" "$core_backup"
  signtool sign /sha1 "$OPENGODAI_WINDOWS_CERT_SHA1" /fd SHA256 /tr "$OPENGODAI_WINDOWS_TIMESTAMP_URL" /td SHA256 "$core_path"
  signtool verify /pa /all "$core_path"
  OPENGODAI_SIGNED_CORE_SHA256=$(perl scripts/release/approved_core.pl digest windows "$native_arch" "$core_path")
  export OPENGODAI_SIGNED_CORE_SHA256
  formal_config=$(mktemp)
  perl -MJSON::PP -e 'print encode_json({bundle=>{windows=>{certificateThumbprint=>$ENV{OPENGODAI_WINDOWS_CERT_SHA1},timestampUrl=>$ENV{OPENGODAI_WINDOWS_TIMESTAMP_URL},digestAlgorithm=>"sha256",tsp=>JSON::PP::true}}})' > "$formal_config"
  set -- "$@" --config "$formal_config"
fi
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) cargo-tauri "$@" -- --locked ;;
  *) export PATH="/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:$PATH"
     cargo-tauri "$@" --runner cargo-xwin -- --locked ;;
esac