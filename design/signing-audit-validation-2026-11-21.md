# Signing and dependency remediation — 2026-11-21

Product version remains **0.1.15**, Android versionCode **1015**. No installed macOS application, helper, live VPN or user configuration was modified. No paid signing account, certificate or cloud service was purchased.

## Signing scope

- Android: a dedicated RSA-3072 developer release certificate is provisioned; private files have mode 0600 outside Git, and the password is protected in Keychain. Public certificate SHA-256 is `e5da38126f673babe5125544cb749fb756ba42c26a71406819e2546e230ca75c`.
- The user explicitly requested removal of obsolete signing. The project legacy keystore copy, its credential and rotation lineage were deleted; release builds no longer fall back to the SDK debug identity. Old-signature installations require configuration export, uninstall and fresh installation. The generic SDK debug keystore is not used as a project distribution identity.
- SDK signature verification passes for API 26–36 with the new certificate and no old lineage. A fresh API 36 emulator installation passed the distribution-certificate test, including a single-certificate signing history. This is not physical-device acceptance.
- macOS: a verified PKCS#10 CSR and non-exportable Keychain private key are prepared. No Developer ID certificate or notarization identity has been issued.
- Windows: the existing local self-signed identity is not represented as publicly trusted. Linux detached signing retains the existing protected Ed25519 release identity.

## Dependency remediation

- The user dropped Android 7: minSdk is now 26, Android 8.0+. Jackson BOM 2.23.0 is enforced in every Android application/library module. All 88 resolved runtime Maven modules were queried against OSV: zero matches, down from 15.
- Active chrono usage was replaced with Jiff 1.0.1. Calendar tests preserve end-of-month/leap-year anniversaries, advance through the spring DST gap and choose the earlier fall-fold occurrence.
- Retired paste and proc-macro-error dependencies were removed from the active graph. Leptos-compatible patches use pastey; GTK macro diagnostics now use syn plus narrowly scoped local adapters. Unexpected panics are propagated, not converted into successful expansion.
- The glib C out-pointer fix is backported without falsely raising its API version. Optimized Linux tests exercise forward/backward/nth/last/collect string iteration.
- zbus 6.5 replaces the deprecated zbus_names/zvariant chain. The compatible Secret Service integration currently uses upstream 6.0.0-rc.1; that explicit RC remains a maintenance consideration. It keeps the original backend and attribute conventions. An isolated Linux fixture successfully read/updated a synthetic secret seeded by the previous backend, and the previous backend read the updated value.
- Ten narrow source patches retain upstream notices, original archive hashes, complete modified-tree hashes and reviewable diffs under `third_party/rust/`. Automated checks reject altered/unrecorded patches. Current original project additions remain AGPL-3.0-only; third-party license notices are retained.

The scan-only lockfile restores all local patches' original registry identities so future advisories remain visible; the build lockfile is unchanged. The Rust raw scan has **zero vulnerability entries and two informational warnings**: the glib safety advisory addressed by the verified source backport, and a chrono maintenance warning for an unused optional upstream feature. The assessment checks the latter's feature-aware all-platform graph and Cargo's all-platform/all-feature inverse tree; it is accepted only while absent from actual builds. Both raw warnings are preserved. There are no advisory ignore rules, unknown-warning exemptions or falsified versions. Go tool and official-core binary audits pass.

## Verification and cleanup

- Unified Rust, Go, IPC, source-integrity, nine-language documentation and presentation checks pass. The native backend reports 108 passed / 8 explicitly ignored; model/parser and syntax-diagnostic checks also pass.
- Shared release WASM builds with the maintained paste replacement.
- Linux application compilation and release-optimized regression tests pass. The separate isolated Secret Service fixture verifies both old-to-new read and new-to-old read without opening the host desktop keyring.
- Android emulator signing/build-ID/IPC/private-engine/legal checks: four passed. UI alignment check: one passed. These tests use synthetic configuration and do not establish live external-node or physical-device acceptance.
- Removed 134 obsolete local installer/archive/staging files, totaling 2,553,783,442 bytes, from explicit generated-output paths. Installed applications, private user data, upstream core assets and published GitHub release history were outside this cleanup.
- Local evidence is retained under `audit/signing-remediation/`; raw/assessed dependency reports are under `audit/engineering/dependencies/`. New clean-source builds receive an internal source-derived identifier; application version numbers are unchanged.

Publicly trusted macOS/Windows signing still requires the relevant external identity. A CSR or local certificate is not evidence of public trust. Hosted CI execution remains subject to the GitHub account's runner/billing availability; local checks are reported separately.
