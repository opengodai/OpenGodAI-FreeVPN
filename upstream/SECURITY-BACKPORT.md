# Xray-core v26.12.22 dependency security backport

2026-12-24 · prepared for 0.1.19, which was not published, and used by release 0.1.20; continues the owner's 2026-12-17 decision for 0.1.18

## Why

XTLS Xray-core v26.12.22 (2026-12-22) replaces the v26.11.9 backport used by 0.1.18. The
official desktop binaries of v26.12.22 still embed pion/dtls 3.1.5: govulncheck reports six
advisories for each of them, all from that one module. The official Android ARM64 library
reports none. Only the desktop cores are therefore rebuilt.

## Input and change

- Base: XTLS/Xray-core tag v26.12.22, commit cb0b20ee851d7fd68a903756b0c6ae3cd6486349.
- Build toolchain: go1.27.5.
- Dependency changed: github.com/pion/dtls/v3 3.1.5 to 3.1.16, with what go mod tidy needs
  for it. No protocol or application source was changed in the core.
- Build flags follow the upstream release workflow, as in the previous backport.
- Android uses the unmodified official libxray-android.zip of the matching libXray release.
  Its hash is in native/toolchain-lock.json and scripts/native/fetch_libxray.sh.

## Configuration change in this core

v26.12.22 no longer accepts nested `vnext` and `servers` outbound settings. Stored nodes keep
their form, so node identities, names and the selection survive an update. The application
flattens the settings when it hands a configuration to the core or exports one.

## Evidence

Evidence lives in the ignored tree audit/upstream-26.12.22/. All scans use govulncheck v1.9.0
and database 2026-12-16. The six rebuilt desktop cores and the official Android library report
zero findings. Hashes of the desktop cores are in upstream/core-pins.json.

The desktop cores are a local security backport, not upstream-signed artifacts. Return to the
official binaries when an XTLS release contains the fixed module, and update both pin files.
