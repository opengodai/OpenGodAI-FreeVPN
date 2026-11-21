# Engineering validation, 2026-11-21

Maintainer record. Application version remains 0.1.15; Android versionCode remains 1015. No installed macOS bundle, helper, route, VPN connection or user configuration was changed by these engineering checks.

## Source and package evidence

The clean-source Android development build is `0.1.15+39fe59d5ea8b` (source commit `39fe59d5ea8b152ef967c35bb1544c1e5bd8030e`). Native-library compression and the existing development signing identity are retained. This development artifact is local and has not replaced the published 0.1.15 release.

The unified pipeline built the APK, checked embedded build ID/source commit and APK signature, exported a portable receipt, collected it on the staging side, rechecked digests, archived exact corresponding source, staged 15 payload files and signed provenance/checksums with the existing protected release key. The full staged set has 19 files including provenance and signatures. Verification with the repository-pinned public key passed. Altering provenance while retaining its signature was rejected. Attempting to publish the development delivery was rejected before any GitHub mutation.

## Checks performed

- Rust library suites: 115 passed (107 backend, 2 model, 6 parser), 8 environment-dependent tests ignored.
- Go engineering tests: all nine test functions passed, including tampered/missing files, traversal, symlinks, mixed IDs, secret payload rejection, explicit IPC contract checks, regression rejection and portable receipt collection/staging.
- Offline libFuzzer runs: import 1,777,270 executions; export/reparse 1,818,598 executions. Both completed without crashes, using the independent parser crate and pinned nightly.
- Shared UI fixture: the complete panels, nine-language, theme and interaction acceptance passed in 99.38 seconds using the built release WASM in isolated Chromium; the separate startup benchmark also passed. No real node configuration or external network was used.
- Android engineering instrumentation: 3 tests passed on the isolated emulator, covering build identity, rejection of removed/unregistered IPC, active snapshot access, private engine-process boundary, large-request cancellation and complete legal documents.
- Nine-language generated documents, presentation checks, Rust formatting, Go tests, Perl/shell syntax and workflow YAML parsing passed.
- Formal core-pin unit checks passed: development builds cannot accept a signed-pin override; malformed formal pins are rejected. The original Mac core cache still matches its committed official digest. Actual certificate-backed notarization/Windows trust flow is untested without the required identities.

## Baseline scope

The repeated clean-source local core run measured median readiness 11.12 ms, loopback SOCKS method negotiation 0.121 ms and core RSS 28.58 MiB. Shared-UI navigation-to-ready was approximately 134.68 ms. These fixture timings do not measure external VPN node establishment or native Tauri shell startup.

Read-only sampling of the existing installed GUI observed median main-process RSS 119.27 MiB and ps CPU percentage 0% during the five-sample window. This excludes separately owned WebView/helper processes and is not total application memory or energy consumption. The active connection was not switched.

Whole-system CPU-package power collection was attempted non-interactively and through the native system authorization dialog; the OS returned administrator authentication failure (-60005). The collector records unavailable status, not zero energy. Native-shell startup, full application-process memory, Android physical-device energy and real-node connection baselines still need dedicated isolated acceptance environments.

## Unresolved release gates

- This environment has no valid Developer ID signing identity/notary configuration. Android formal alias credentials and the Windows certificate-store signing configuration are not provisioned. Existing identities were not rotated or regenerated.
- RustSec reports zero vulnerability entries and seven maintenance/unsound warnings: chrono, paste, proc-macro-error, zbus_names, zvariant, zvariant_derive and glib. No ignore was added.
- OSV reports 15 Jackson advisory matches across 88 resolved Android runtime Maven modules. The current Android minimum SDK remains 24; the newer upstream Jackson requirements need compatibility work before a dependency change.
- Go tool-code and bundled core-binary vulnerability checks passed for the inspected host artifacts.
- Formal publication is blocked by missing signing prerequisites and unresolved dependency findings. Workflow files are configured; remote CI availability and success must be checked separately from local test results.

See `docs/ENGINEERING.md` for the unified commands, explicit measurement scopes and signing/upgrade prerequisites. Raw local evidence is under `audit/engineering/` and is excluded from Git.

The follow-up verification change checks both detached signatures whenever signed provenance is present, validates product/Cargo/application version agreement, rejects unexpected formal payload filenames on load as well as creation, and rejects publication-version mismatch. The existing signed development delivery remained verifiable; its deliberately altered provenance was rejected with a bad-signature result. These follow-up changes affect engineering tools and permission-file formatting, not the staged Android application code.
