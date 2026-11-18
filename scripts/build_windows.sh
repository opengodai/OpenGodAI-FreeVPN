#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
export RUSTUP_TOOLCHAIN=stable
cd "$project_root"
(cd tools && go run ./cmd/upstream -os windows -arch amd64 -version v26.11.9 -out ../artifacts/windows-x64/core)
perl scripts/build_ui.pl
perl scripts/build_brand.pl
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) exec cargo-tauri build --target x86_64-pc-windows-msvc --bundles nsis --ci ;;
  *) export PATH="/opt/homebrew/opt/llvm/bin:/opt/homebrew/opt/lld/bin:$PATH"
     exec cargo-tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis --ci ;;
esac
