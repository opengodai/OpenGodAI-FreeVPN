#!/bin/sh
# Run only in a disposable Linux builder, never against a desktop user's keyring.
set -eu
[ "$(uname -s)" = Linux ] || { echo 'Linux fixture required.' >&2; exit 2; }
[ "${OPENGODAI_KEYRING_FIXTURE:-}" = isolated ] || { echo 'Set OPENGODAI_KEYRING_FIXTURE=isolated in a disposable builder.' >&2; exit 2; }
project_root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
fixture=$(mktemp -d)
trap 'rm -rf "$fixture"' EXIT HUP INT TERM
mkdir -p "$fixture/seed/src" "$fixture/runtime" "$fixture/data" "$fixture/config"
chmod 700 "$fixture/runtime" "$fixture/data" "$fixture/config"
cat > "$fixture/seed/Cargo.toml" <<'TOML'
[package]
name = "secret-service-existing-format-fixture"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
keyring = "=4.2.0"
TOML
cat > "$fixture/seed/src/main.rs" <<'RUST'
fn main() {
    let entry=keyring::Entry::new("ai.opengod.freevpn.audit-fixture","migration-fixture").unwrap();
    if std::env::args().nth(1).as_deref()==Some("seed") {
        entry.set_secret(b"synthetic-existing-secret").unwrap();
    } else {
        assert_eq!(entry.get_secret().unwrap(),b"synthetic-updated-secret");
        entry.delete_credential().unwrap();
    }
}
RUST
# An independent workspace intentionally uses the previously shipped registry
# backend to seed its format. No retired library is added to the product graph.
cargo build --manifest-path "$fixture/seed/Cargo.toml" --target-dir "$fixture/target"
cat > "$fixture/session.sh" <<'SH'
set -eu
printf '%s' 'isolated-fixture-password' | gnome-keyring-daemon --unlock --components=secrets
"$1" seed
cd "$2"
cargo test --locked --release -p ai-free-vpn-platform-checks secret_service_reads_existing_credentials -- --ignored
"$1" verify
SH
unset GNOME_KEYRING_CONTROL
export XDG_DATA_HOME="$fixture/data" XDG_RUNTIME_DIR="$fixture/runtime" XDG_CONFIG_HOME="$fixture/config"
dbus-run-session -- sh "$fixture/session.sh" "$fixture/target/debug/secret-service-existing-format-fixture" "$project_root"
