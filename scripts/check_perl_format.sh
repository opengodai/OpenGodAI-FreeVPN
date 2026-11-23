#!/bin/sh
set -eu
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
cd "$project_root"
expected_version="This is perltidy, v20260826"
if [ "$(perltidy -v | sed -n '1p')" != "$expected_version" ]; then
  printf '%s\n' "Perl::Tidy 20260826 is required for the repository format check." >&2
  exit 1
fi
find scripts -type f -name '*.pl' -exec sh -c '
  result=0
  for source do
    perltidy -pro=.perltidyrc -ast -st -se "$source" >/dev/null || result=1
  done
  exit "$result"
' perl-format {} +
