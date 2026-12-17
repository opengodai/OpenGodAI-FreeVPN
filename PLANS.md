# FreeVPN delivery plan

## Target and constraints

Maintain the four-platform client on Rust, Leptos, Tauri, official Xray and native services. Preserve encrypted configuration, zero VPN history, no advertising or telemetry, nine languages and the approved dove. Defer iOS. Never touch the installed Mac app, helper or active connection during development.

The published baseline is v0.1.17 (57039fd844aa). The starting main revision is 57170477a3e9. Keep the published version and download links until an authorized release. Use one committed source per candidate. Do not update old artifacts in place.

## Decisions and gates

1. Protect distribution. A tag must not publish the source archive independently of signed installers. Parse the official Go scanner event stream, verify core pins and fail on findings or incomplete scans. Distinguish upstream matches from confirmed runtime impact. Keep dependency evidence in the ignored audit tree.
2. Restore dependable checks. Run fast Go checks and impacted suites locally. Ensure CI inspects nested modules, tests the UI, and keeps diagnostics when a dependency check fails. Remote billing and runner availability are separate from test results.
3. Improve connection reliability. Reuse the desktop controller, reject stale startup and recovery requests, preserve explicit disconnect and expose only implemented capabilities. Use isolated tests with synthetic data. Keep native permission prompts and protection boundaries.
4. Verify DNS, routing, encrypted state, interface translations, network recovery and installer contents. Check the actual toolchain and record skipped checks. Keep customer guides aligned with shipped capabilities.
5. Sign and distribute only after complete security review, trusted platform signing, the device matrix below, verified provenance, release authorization and the portfolio release check. Never use a development build to satisfy a formal gate.

## Acceptance matrix

Record build ID, source SHA, package SHA-256, OS/architecture, device type, date, and outcome separately per target. Never record real credentials, browsing or DNS history. An emulator, cross-build or container cannot close a physical-device row.

| Target | Package | Evidence required before stable release |
| --- | --- | --- |
| macOS ARM64 | DMG and ZIP | Developer ID, notarization and a separate test Mac |
| Android ARM64 | APK | Distribution certificate, physical device, consent, network changes, background and energy |
| Windows x64 and ARM64 | EXE per architecture | Trusted signing, native install, service and recovery on each |
| Linux x64 and ARM64 | DEB and RPM per architecture | Native install, keyring, privileges and cleanup on each |

For every row verify fresh install, existing encrypted data upgrade and recovery, signed update, node import, subscriptions, connect, switch, failure, cancel, reconnect, sleep/wake, DNS and dual-stack routing, return to the original network, uninstall and rollback. The proposed endurance targets are 100 cycles and a 72-hour soak on isolated devices. Compare startup, memory, CPU and battery with a same-device baseline. Verify all languages and keyboard/touch paths.

## Isolation and rollback

Use test-only roots, loopback fixtures and disposable emulators. Stop each failed gate and preserve its evidence. Correct and repeat the affected check before advancing. Revert scoped source commits if necessary. Retain the previous signed package and a tested encrypted configuration recovery path. Never force-push, replace an existing tag or change production credentials.

## Evidence ledger

- 2026-12-15 intake. GitHub main matched the clean local checkout. The release assessment covers nine packages and reports incomplete formal audit and device acceptance. The local nightly recorded 145 passing and 11 ignored Rust tests. Cloud jobs are not available as fresh passing evidence.
- Go scanner JSON mode can return success with findings, per [official documentation](https://pkg.go.dev/golang.org/x/vuln/cmd/govulncheck). The previous release tag job also published independently of the formal release tool. The tag job now archives source and the SBOM only. The formal publication command checks signatures, checksums and scan results.

### 2026-12-15 stabilization

- Startup and recovery use the desktop connection controller. Legacy settings on Linux and Windows cannot silently enable new behavior. The Windows supervisor checks adapter ownership, limits crash retries and keeps the recovery record until cleanup succeeds. Test the elevated recovery path, interrupted cleanup and consent cancellation on both native Windows architectures.
- The fast check includes the nested Go module. Local nightly passed 149 regular Rust tests with 11 initially ignored, then ran the four isolated core tests. Both offline browser tests passed separately. The offline first-run page now uses a checked-in synthetic fixture. The unified check passed, including 702 entries in each of nine languages and the approved presentation resources.
- The three parser and routing fuzz targets ran for 31 seconds each, with 5,229,792 total executions and no crash. These are bounded smoke tests.
- The development APK `0.1.17+57170477a3e9.dirty.76572416cf91` (SHA-256 `57a96c3121160022de02a6b9c34ce2a13ef158459f832f9fadd6e15b4b2f2adc`) passed six groups on an isolated Android API 37 ARM64 emulator. The 26 test invocations include repeated checks. Camera input was a synthetic frame. The API 26–37 signer check is static. The APK predates subsequent desktop and tooling edits and cannot represent the eventual release candidate.
- Windows x64 and ARM64 passed locked library checks via cargo-xwin. Linux x64 and ARM64 passed locked offline library checks, synthetic Secret Service credential migration and the optimized glib regression in disposable containers. The x64 builder used emulation. No native install or full network acceptance is implied.
- The previous signed delivery passed the updated verifier with 29 payload files, the exact checksum list and both detached signatures. Tag automation archives an SBOM and source. macOS formal preflight still lacks Developer ID and notarization configuration. Windows lacks signing certificate and timestamp configuration on this host. Android and Linux preflight passed. No formal build or release was attempted.
- The local security job passed for tracked files and source dependencies. RustSec reported zero vulnerabilities and two assessed warnings. The inactive chrono entry and verified glib backport remain visible. Both Go tool modules passed with Go 1.27.5. Module verification, vet and the engineering race test passed.
- The six pinned official Go binaries still require review. The 2026-12-11 Go database reported 15 advisory identifiers with symbol matches in each desktop binary and 8 in the Android library. Keep distribution blocked until the official core inputs pass the full scan. Do not substitute a third-party build. The separate Android Maven scan reported zero matches for 88 modules.
- Keep the ignored evidence in `audit/completion-5717047/`. Preserve failures alongside corrected runs. Cloud CI still needs available billing capacity and an eligible self-hosted runner. Validate every row above on a common clean source before final acceptance.

### 2026-12-15 Linux installer and local proxy recovery

- The clean development baseline `4c11ba9788d6` produced DEB and RPM on both architectures. Inspection found group-writable RPM files in a checkout created with umask 0002. The rebuilt ARM64 pair passed the strict comparison after correcting source modes and using 0022. Use a clean checkout with safe permissions. Receipt issuance now checks the packaged executable including Tauri's format marker, pinned assets, tracked notices, launcher and permissions.
- The ARM64 DEB migrated synthetic state, reopened encrypted data and passed removal in an offline Ubuntu guest. The Fedora 45 ARM64 baseline RPM installed and passed rpm verification. Removal left empty directories. Test the new final-removal script with both empty and occupied directories.
- A forced exit in the installed ARM64 proxy fixture previously reported success and left a named plaintext input. Local proxy and probe inputs now pass through detached handles. Record cancellation, forced exit, parent exit, SOCKS negotiation and repeated clean stops on the rebuilt packages. Keep privileged TUN tests separate.
- Preserve receipts, failed checks and corrected measurements under `audit/linux-4c11ba9/`. The package fixture in `docs/ENGINEERING.md` is limited to disposable Linux guests and synthetic state. Keep physical devices, native routing, a prolonged soak, trusted signing and review of the pinned core findings open.

### 2026-12-15 Verification status and follow-up

- Clean development source `e20e22143179` passed the 32-file and launcher checks for four Linux packages. Ubuntu 24.04 DEB and Fedora 45 RPM guests ran the local proxy fixture on ARM64 and emulated x64. All four installed builds passed cancellation, unexpected core exit, parent loss and 100 clean stop cycles each. Both RPM uninstalls removed empty directories and preserved a separate sentinel on a second install. DNF used its default local package policy with prechecked development digests. Direct rpm installation rejected the unsigned ARM64 package. No signature acceptance is implied.
- Both DEBs reopened encrypted synthetic state. A real click in the offline UI confirmed a working local listener with no named proxy input and a failed external check. After forcing the core to exit in the ARM64 fixture, the old probe code masked the new error in the UI. Give the current exit priority, retain the prior request result and localize the banner with a safe support code. Check the new build separately.

### 2026-12-15 Formal release controls

- Source `43f7f0f01ebf` has four development Linux installers and a development Android APK. Both Ubuntu guests retained encrypted synthetic state across same-version DEB replacement. The two DEBs and two Fedora RPMs passed 100 isolated proxy cycles per installer. ARM64 used a VM and x64 used Rosetta. Eight Android API 37 emulator invocations passed. See `audit/linux-4c11ba9/report.md`. Keep all physical rows open.
- The official XTLS release API still returned v26.11.9. No replacement was selected. Keep the six-binary security review open. The existing v0.1.17 remote tag resolves to `57039fd844aa`. Never repoint it.
- Prior formal verification accepted 14 incomplete or inconsistent synthetic cases. Require six matching builder identities, nine installer records and the full source, notices and public verification files. Keep the signed physical-device review private and require explicit approval. Validate the unchanged candidate before and after the dependency audit. The portfolio check must pass before signing and publishing. Check both tag commits, preserve existing draft assets and stop on any mismatch.
- Follow the [internal release procedure](docs/ENGINEERING.md#device-evidence-and-release-approval). Evidence from synthetic tests only verifies the controls. It cannot attest to actual device operation, signature issuance or approval. Keep the original failed cases and later results in `audit/release-43f7f0f/`.

### 2026-12-15 Connection recovery and state privacy

- Four isolated regressions on the previous logic reproduced an inherited probe failure, automatic guard release on retry, an interrupted node switch lost on sleep and an unnecessary reconnect during a supervised retry. Bind verification to the core launch and user request. A guarded network change rechecks connectivity in place. Preserve the pending switch across sleep and invalidate it on a later explicit action. Recheck cancellation before launching and reporting readiness.
- When a Linux supervisor cannot confirm cleanup, use the same authorized executable in cleanup-only mode. Validate the requesting UID, parent executable, private runtime and exclusive recovery lock. Keep the recovery record until a clean acknowledgment. Only discard a refused first launch when the original authorization record remains untouched and no previous recovery existed. See the [polkit return values and caller identity](https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html).
- Delete the decrypted GUI tunnel input after the supervisor reports connected or its launcher exits. Check permission denial, interrupted cleanup, retained protection and actual DNS and route restoration on isolated native machines. No installed Mac helper or live network was used.
- Android orders engine transitions independently of the start or stop ticket. Keep only lifecycle data, the statistics port, generation, a safe error code and process-scoped ordering data in the private journal. A previous process cannot supply the initial journal nonce. Skip unchanged writes and handle invalid state and version lookup failure independently.
- Keep the source and correction records in `audit/recovery-9040ed8/`. The corrected local focused run passed 36 backend tests, with the live HTTPS test skipped. One UI message test and two offline browser tests passed. Keep privileged native checks, sustained recovery, physical-device validation, security review, platform signing and release open.

### 2026-12-15 Recovery verification and encrypted Android upgrades

- Client source `eb78624c5f67` passed local fast, nightly and source-security checks. The registry fallback revalidated 651 Rust entries after timeouts. Two assessed Rust warnings remain. The six pinned binary matches still require review. The two Windows targets passed library checks. Eighteen concurrent controller and power tests passed in each of 100 runs with synthetic drivers. This is separate from device cycling.
- Both Linux test builds passed 21 focused tests. The offline ARM64 guest also exercised the actual cleanup command with synthetic recovery records, a held lock and invalid caller identities. No live TUN session or system authorization was used. On x64 Rosetta, the parent executable resolved to the translator. The helper refused the cleanup request as designed. Keep the original failure and require separate full-system testing.
- The API 37 ARM64 emulator ran the development APK with SHA-256 `a6fb99e5d719632e337a4cf58c79b4c9de332c056b8158c7c1e0bdd6fc7cca8d`. Signing, DNS and isolation passed eight test invocations. Two additional lifecycle cases and a UI process restart confirmed that the original engine and loopback connection survived. The app and its journal now use process-scoped ordering.
- The v0.1.13 plaintext APK uses the retired certificate and failed the compatibility check before installation. The [encrypted upgrade procedure](docs/ENGINEERING.md#encrypted-android-upgrade) verified same-version replacement from the published v0.1.17 APK, SHA-256 `f31e95dfe49dd7c227346da7b8b0a61b170828330002c7bef7454e2843c71e87`. Three invocations verified encrypted synthetic settings, capabilities, replacement and reopening. Preserve separate gates for a future version increase and physical phones. Test harness changes do not change the verified client binary.

### 2026-12-15 Local proxy readiness

- The full x86_64 Linux guest reproduced a refused first connection on `eb78624c5f67`. The supervisor had announced readiness after a fixed 500 ms wait. Preserve the failure in `audit/recovery-9040ed8/linux/qemu/serial.log`. Recheck the unchanged guest fixture before packaging Linux.
- Forward the generated configuration over stdin. Check the selected loopback port and require a successful [SOCKS5 method selection](https://www.rfc-editor.org/rfc/rfc1928.html#section-3) with the core still alive. No destination or credentials are sent in the probe. This verifies local readiness only. Keep Internet reachability and privileged tunnel checks separate.
- Seven focused tests cover configuration selection with statistics enabled, large and invalid inputs, delayed or rejected negotiation, blocked input, timeout, cancellation and managed node status. The macOS node probe checks the supervisor result in a fresh directory. Rebuild the desktop packages from the corrected source. Preserve earlier diagnostics separately.
- The Android emulator also passed 11 feature checks, one synthetic camera case and six alignment checks on the APK above. All nine groups total 35 test invocations including repeated signing checks. Physical camera and phone checks remain open.

### 2026-12-17 Intake and official-core advisory review

- Intake: local main and origin/main are both `2767302b950a`; the worktree is clean. `./scripts/project identity` reports `0.1.17+2767302b950a`, and the baseline development delivery still verifies all 25 artifacts. A fresh `./scripts/project check` passed (164 tests, 11 ignored, 702 entries in each of nine languages). Keep the records in `audit/takeover-20261217/`. The published v0.1.17 tag and its assets were not changed.
- Upstream status: the latest XTLS Xray-core and libXray releases are still v26.11.9 and the official binaries embed Go 1.27.3. Main at `8822721` has x/net 0.65.0 and x/crypto 0.61.0 (`55fd3b8`), compress 1.20.4 (`02cf0f6`) but pion/dtls/v3 is still 3.1.5. PR #7616 (dtls 3.1.16, Go 1.27.5 minimum) was closed unmerged on December 10. libXray main has dtls 3.1.15 and compress 1.20.3 but still uses Go 1.27.3, x/net 0.62.0 and x/crypto 0.58.0. The nightly gate is queued for a self-hosted macOS ARM64 runner; recent push jobs did not execute.
- New scans with govulncheck v1.9.0 and the 2026-12-16 database reproduce 15 advisories for each of the five desktop cores and 8 for Android. A source scan of v26.11.9 with its Go 1.27.3 marks 8 as symbol-level (6859, 6865, 7037, 7038, 7039, 7049, 7051, 7052), the six DTLS advisories at package level only and openpgp at module level. With Go 1.27.5 only 6865 and 7051 remain symbol-level. Manual review finds a product path for 6865 through the Firefox 148 fingerprint's zstd certificate compression (the govulncheck `sync.Pool` trace is coarse) and a config/DoH path for 7051. Server-only Hysteria masquerade paths are not exposed because the runtime replaces imported inbounds. Absence of a match is not a fix.
- Isolated source candidate: official main `8822721` plus pion/dtls/v3 3.1.16, built with Go 1.27.5. The source scan and five binary scans report zero findings; five targets build; the four ignored official-core tests pass after a temporary swap and the original pin is restored. This is a repair-validation candidate only: no pin changed and no official artifact or release was produced. Keep formal distribution blocked until XTLS publishes fixed official binaries/libXray and the six-binary audit passes.
- Record and evidence: `audit/core-advisories-20261217/report.md`, `summary.json` and raw scans. The next official update must include Go 1.27.5+, x/net 0.64.0+, a patched x/crypto, compress 1.20.2+ and pion/dtls/v3 3.1.16+. Then update both pin files with the upstream tool, rerun the six binary scans, source scan, fast check and `check_core.sh`, then the existing formal gate. Never repoint v0.1.17.

### 2026-12-17 Reliability and audit hardening

- Added a regression test that imported server inbounds (including Hysteria) are replaced by the owned `vpn-in`/`proxy-in` listeners in both runtime modes. This locks the boundary used to set aside server-only advisory paths. The first full fast run exposed a pre-existing parallel-test flake: two macos_privilege fixtures could share a nanosecond-derived directory name (AlreadyExists). Use a process-local atomic sequence; the module passed 20 rounds with 16 test threads.
- The same clock collision was reproduced for `private_fs::private_write` (16 threads, barrier-aligned writes: AlreadyExists). Add a process-local atomic name sequence and a 64-attempt AlreadyExists retry; a 16-thread regression test now passes. This prevents concurrent state saves from failing only because macOS repeats SystemTime nanoseconds. Keep the pre-fix failure log.
- Release-gate hardening from the audit review: the govulncheck config must equal the pinned v1.9.0 (not merely non-empty); source-mode scans must report Go 1.27.5 (the SBOM go_version is checked). Linux installer inspection now reads the DEB control archive and allows only control and md5sums (maintainer scripts are rejected), and rejects any RPM scriptlet other than the exact approved POSTUN. Add negative tests; real `./scripts/project audit-go-tools` and the 166-test fast check passed (11 ignored).
- Evidence in `audit/takeover-20261217/check-after-hardening.log`, `private-fs-pre-fix2.log`, `private-fs-post-fix.log`, `macos-privilege-20-rounds.log`, and the dependency assessment. Native device acceptance, signing, the official core security review and formal release remain open.

### 2026-12-17 DNS validation follow-up

- Fixed DoH server validation: both main and direct DNS servers now require an IP or an https URL with a non-empty raw authority, a URL host, and no credentials. The URL parser alone normalises `https:///dns-query` to host `dns-query`; the raw authority check rejects it, along with `https://`. Added a table test for both fields and valid IP/IPv6/DoH values. The final full fast check after the DNS change passed (167 tests, 11 ignored; check-final-dns.log) and Go vet passed.
- Review finding (fixed in the next round): `network.rs` collected `direct-dns` domains from every enabled direct rule without respecting first-match order. An earlier proxy domain rule does not remove a later direct domain from the direct resolver's domain list, and direct rules carrying IP/port/network conditions also contribute their domains. This can send DNS for a proxied domain to the direct resolver. Needs an effective-domain analysis that follows rule order and conditions, plus a regression test; do not treat domain-scoped DNS as fully reviewed before then.

### 2026-12-17 Goal round 1: ordered direct DNS scope

- Fixed the previously recorded direct-dns order leak. Only enabled, unconditional direct-domain rules can select the tagged direct resolver; an earlier enabled non-direct domain rule that could match the candidate removes it. Known literal forms (`full:`, `domain:`, `keyword:` and unprefixed substring) use a conservative overlap check with Unicode lowercase folding; unknown matcher types such as regexp/geosite/ext and ambiguous overlaps are excluded. Duplicate direct domains are stored once.
- Added `direct_dns_domains_follow_first_match_order` covering shadowed direct domains, reversed order, partial full-name shadowing, conditional direct rules, unknown-pattern shadowing and deduplication. Scope is domain-only first match, as documented; IP/port/network conditions cannot select the direct resolver.
- Evidence: local focused test, full fast check (`audit/takeover-20261217/check-round1-direct-dns.log`, 168 tests, 11 ignored) and all four official-core tests with the pinned core (`check-core-round1.log`).

### 2026-12-17 Goal round 3: direct-dns review corrections

- Independent re-review found two remaining false negatives: a preceding non-direct rule with only IP/port/network conditions could shadow candidate domains without a domain condition being recorded, and Xray's `ext-domain:` / `ext-site:` prefixes were classified as plain substrings. Fixed: a non-direct rule without domain conditions now conservatively blocks all later direct-domain candidates; both extended prefixes are unknown (`Other`).
- Lowercase matching now follows Go's simple Unicode lowercase mapping (e.g. U+0130) instead of Rust's expanding `to_lowercase`. Added cases for condition-only shading, both extended prefixes and that mapping.
- The conservative over-exclusion of unknown matcher types is intentional and documented. Full workspace Rust tests and the fast check passed again after the corrections.
- Second independent review: RPM allows a scriptlet interpreter program with an empty body, so body-only checks were incomplete. Every scriptlet body is now paired with its *PROG field and POSTUNPROG must also be (none). The delivered packages report (none) for all program fields; Go tests and vet pass.
