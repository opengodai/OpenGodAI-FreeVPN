#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT"
PATH="$PATH:$HOME/.cargo/bin:$HOME/go/bin:$HOME/.local/bin"
export PATH
PYTHON=""
for candidate in \
  "${AGENT_OS_ROOT:+$AGENT_OS_ROOT/.venv/bin/python}" \
  "$ROOT/.venv/bin/python" \
  python3.14 \
  python3 \
  python3.11; do
  [[ -n "$candidate" ]] || continue
  if command -v "$candidate" >/dev/null 2>&1 &&
    "$candidate" -m pip_audit --version >/dev/null 2>&1; then
    PYTHON="$candidate"
    break
  fi
done
PYTHON="${PYTHON:-python3}"
FAILED=0

fail() {
  printf 'security: %s\n' "$1" >&2
  FAILED=1
}

SECRET_RE='(sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16})'
# Report file names only. A matching credential must never be written to CI logs.
if git grep -l -I -E -e "$SECRET_RE" -- . >&2; then
  fail "credential-like material found in tracked workspace files"
elif [[ "$?" -ne 1 ]]; then
  fail "cannot inspect tracked workspace files"
fi

./scripts/project audit-rust || fail "Rust audit incomplete or unresolved advisories"
./scripts/project audit-go-tools || fail "Go audit incomplete or unresolved advisories"

# The project audit projects vendor identities for the application. Keep the
# independent fuzz harness and any future non-vendored modules in scope.
while IFS= read -r lock; do
  case "$lock" in
    Cargo.lock|*vendor*|*third_party*|*target*|*/source/package/*) continue ;;
  esac
  if ! result="$(cargo audit --file "$lock" 2>&1)" || [[ "$result" == *error:* ]]; then
    printf '%s\n' "$result" >&2
    fail "cargo audit incomplete or advisories reported in $lock"
  fi
done < <(git ls-files '*Cargo.lock')

while IFS= read -r modfile; do
  case "$modfile" in
    tools/go.mod|tools/torbundle/go.mod|*vendor*|*third_party*|*/source/package/*) continue ;;
  esac
  (cd "$(dirname "$modfile")" && govulncheck ./...) || fail "Go audit failed in $modfile"
done < <(git ls-files '*go.mod')

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  case "$dir" in
    *node_modules*|*vendor*|*/source/package|*/source/package/*) continue ;;
  esac
  (cd "$dir" && npm audit --audit-level=high) \
    || fail "npm audit reported high/critical advisories in $dir"
done < <(git ls-files | grep -E '(^|/)package-lock\.json$' || true)

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  if command -v pnpm >/dev/null 2>&1; then
    (cd "$dir" && pnpm audit --audit-level high) \
      || fail "pnpm audit reported high/critical advisories in $dir"
  else
    fail "pnpm is required for auditing $dir"
  fi
done < <(git ls-files | grep -E '(^|/)pnpm-lock\.yaml$' || true)

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  if command -v yarn >/dev/null 2>&1; then
    (cd "$dir" && yarn npm audit --severity high) \
      || fail "yarn audit reported high/critical advisories in $dir"
  else
    fail "yarn is required for auditing $dir"
  fi
done < <(git ls-files | grep -E '(^|/)yarn\.lock$' || true)

if [[ -f requirements.txt ]]; then
  if "$PYTHON" -m pip_audit --version >/dev/null 2>&1; then
    "$PYTHON" -m pip_audit -r requirements.txt || fail "pip-audit reported vulnerabilities"
  else
    fail "pip-audit is required for Python requirement auditing"
  fi
elif [[ -f pyproject.toml ]]; then
  if "$PYTHON" -m pip_audit --version >/dev/null 2>&1; then
    "$PYTHON" -m pip_audit . || fail "pip-audit reported vulnerabilities"
  else
    fail "pip-audit is required for Python project auditing"
  fi
fi

if [[ -f Dockerfile ]] && command -v trivy >/dev/null 2>&1; then
  trivy config --exit-code 1 --severity HIGH,CRITICAL . \
    || fail "trivy reported HIGH/CRITICAL configuration findings"
fi

if [[ "$FAILED" -ne 0 ]]; then
  exit 1
fi
printf 'security scan passed\n'
