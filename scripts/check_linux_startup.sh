#!/usr/bin/env bash
# Run as an ordinary user in a disposable Linux CI guest after package installation.
# Only synthetic settings and a private D-Bus, keyring and display are used.
set -euo pipefail
[[ "$(uname -s)" == Linux && "$EUID" != 0 && "${OPENGODAI_PACKAGE_FIXTURE:-}" == isolated ]] || {
  echo "Requires an isolated Linux guest and a non-root account." >&2
  exit 2
}
app=/usr/bin/ai-free-vpn
core='/usr/lib/OpenGodAI FreeVPN/xray/xray'
[[ -x "$app" && -x "$core" ]]
"$core" version > /dev/null
output=${1:?output directory required}
mkdir -p "$output"
output=$(cd "$output" && pwd)
fixture=$(mktemp -d)
trap 'rm -rf -- "$fixture"' EXIT
export HOME="$fixture/home" XDG_DATA_HOME="$fixture/data" XDG_CONFIG_HOME="$fixture/config"
export XDG_RUNTIME_DIR="$fixture/runtime" XDG_CACHE_HOME="$fixture/cache" WEBKIT_DISABLE_COMPOSITING_MODE=1
unset GNOME_KEYRING_CONTROL DBUS_SESSION_BUS_ADDRESS DISPLAY XAUTHORITY
umask 077
mkdir "$HOME" "$XDG_RUNTIME_DIR" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME"
export store="$XDG_DATA_HOME/ai.opengod.freevpn"
mkdir "$store"
cat > "$store/profiles.json" <<'JSON'
{"profiles":[{"summary":{"id":"fixture","name":"Local migration fixture","city":"","country":"","protocol":"SOCKS","transport":"TCP"},"outbound":{"protocol":"socks","settings":{"servers":[{"address":"192.0.2.1","port":1080}]}}}],"selected":"fixture","mode":"socks"}
JSON
printf '%s\n' '{"autoConnect":false,"autoReconnect":false}' > "$store/network.json"
printf '%s\n' '{"language":"en"}' > "$store/preferences.json"

# Keep the secret service alive while the application itself is restarted.
timeout 120s dbus-run-session -- xvfb-run -a -s "-screen 0 1280x960x24" bash -seu -- "$output" "$app" <<'SESSION'
set -o pipefail
printf '%s' 'isolated-package-fixture' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
for phase in migration reopen; do
  "$2" > "$1/$phase.log" 2>&1 &
  pid=$!
  trap 'kill "$pid" 2>/dev/null || true' EXIT
  rendered=false
  for attempt in {1..30}; do
    sleep 1
    kill -0 "$pid"
    [[ -s "$store/profiles.json" ]] || continue
    import -window root "$1/$phase.png"
    if [[ "$(identify -format '%k' "$1/$phase.png")" -gt 128 ]]; then
      rendered=true
      break
    fi
  done
  [[ "$rendered" == true ]]
  for file in "$store/profiles.json" "$store/network.json"; do
    [[ "$(od -An -N8 -tx1 "$file" | tr -d ' \n')" == 4f4756504e000100 ]]
    [[ "$(stat -c %a "$file")" == 600 ]]
  done
  if [[ "$phase" == migration ]]; then
    sha256sum "$store/profiles.json" "$store/network.json" > "$HOME/encrypted.sha256"
  else
    sha256sum -c "$HOME/encrypted.sha256"
  fi
  kill -0 "$pid"
  kill "$pid"
  wait "$pid" || [[ $? == 143 ]]
  trap - EXIT
  echo "Installed application passed $phase"
done
SESSION
