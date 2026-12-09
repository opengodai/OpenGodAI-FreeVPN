#!/usr/bin/env bash
set -euo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT"
PATH="$HOME/.cargo/bin:$HOME/go/bin:$HOME/.local/bin:$PATH"
export PATH
PYTHON="python3"
if [[ -n "${AGENT_OS_ROOT:-}" && -x "$AGENT_OS_ROOT/.venv/bin/python" ]]; then
  PYTHON="$AGENT_OS_ROOT/.venv/bin/python"
elif [[ -x "$ROOT/.venv/bin/python" ]]; then
  PYTHON="$ROOT/.venv/bin/python"
elif command -v python3.11 >/dev/null 2>&1; then
  PYTHON="python3.11"
fi
FAILED=0

fail() {
  printf 'security: %s\n' "$1" >&2
  FAILED=1
}

if command -v rg >/dev/null 2>&1; then
  SECRET_RE='(sk-[A-Za-z0-9]{20,}|ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16})'
  SECRET_HITS="$(rg -n -I --hidden \
    --glob '!.git/**' \
    --glob '!node_modules/**' \
    --glob '!target/**' \
    --glob '!dist/**' \
    --glob '!var/**' \
    -e "$SECRET_RE" . 2>/dev/null || true)"
  if [[ -n "$SECRET_HITS" ]]; then
    printf '%s\n' "$SECRET_HITS" >&2
    fail "credential-like material found in tracked workspace files"
  fi
else
  fail "ripgrep is required for the fallback secret scan"
fi

if command -v cargo-audit >/dev/null 2>&1; then
  while IFS= read -r lock; do
    dir="$(dirname "$lock")"
    case "$dir" in
      *vendor*|*third_party*|*target*|*/source/package|*/source/package/*)
        continue
        ;;
    esac
    (cd "$dir" && cargo audit) \
      || fail "cargo audit reported advisories in $dir"
  done < <(git ls-files | rg '(^|/)Cargo\.lock$' || true)
elif git ls-files | rg -q '(^|/)Cargo\.lock$'; then
  fail "cargo-audit is required for Rust dependency auditing"
fi

if command -v govulncheck >/dev/null 2>&1; then
  while IFS= read -r modfile; do
    dir="$(dirname "$modfile")"
    case "$dir" in
      *vendor*|*third_party*|*/source/package|*/source/package/*) continue ;;
    esac
    (cd "$dir" && govulncheck ./...) \
      || fail "govulncheck reported vulnerabilities in $dir"
  done < <(git ls-files | rg '(^|/)go\.mod$' || true)
elif git ls-files | rg -q '(^|/)go\.mod$'; then
  fail "govulncheck is required for Go dependency auditing"
fi

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  case "$dir" in
    *node_modules*|*vendor*|*/source/package|*/source/package/*) continue ;;
  esac
  (cd "$dir" && npm audit --audit-level=high) \
    || fail "npm audit reported high/critical advisories in $dir"
done < <(git ls-files | rg '(^|/)package-lock\.json$' || true)

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  if command -v pnpm >/dev/null 2>&1; then
    (cd "$dir" && pnpm audit --audit-level high) \
      || fail "pnpm audit reported high/critical advisories in $dir"
  else
    fail "pnpm is required for auditing $dir"
  fi
done < <(git ls-files | rg '(^|/)pnpm-lock\.yaml$' || true)

while IFS= read -r lock; do
  dir="$(dirname "$lock")"
  if command -v yarn >/dev/null 2>&1; then
    (cd "$dir" && yarn npm audit --severity high) \
      || fail "yarn audit reported high/critical advisories in $dir"
  else
    fail "yarn is required for auditing $dir"
  fi
done < <(git ls-files | rg '(^|/)yarn\.lock$' || true)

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
