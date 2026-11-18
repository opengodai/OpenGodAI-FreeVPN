#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
cd "$project_root/tools/torbundle"
exec go run . -root "$project_root" -platform "${1:?macos or android-aarch64 required}"
