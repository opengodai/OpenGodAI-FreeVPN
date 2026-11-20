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
(cd tools && go run ./cmd/upstream -os windows -arch "$upstream_arch" -version v26.11.9 -out "../artifacts/windows-$label/core")
perl scripts/build_ui.pl
# Existing approved icons are shared by Windows architectures. Do not regenerate Mac assets.
perl scripts/check_brand.pl
config="src-tauri/tauri.windows-$label.conf.json"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) exec cargo-tauri build --target "$target" --config "$config" --bundles nsis --ci -- --locked ;;
  *) export PATH="/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:$PATH"
     exec cargo-tauri build --runner cargo-xwin --target "$target" --config "$config" --bundles nsis --ci -- --locked ;;
esac
