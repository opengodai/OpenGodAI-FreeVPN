# Engineering workflow

This document is for maintainers. The product version is **0.1.20**. Internal build IDs additionally identify source/build revisions within each application version.

## Unified entry point

Run commands from the repository root. The entry point uses the existing Go tools module and pinned project toolchains; it does not install, replace or stop the installed application.

```sh
./scripts/project identity
./scripts/project provision-signing
./scripts/project check
./scripts/project doctor -platform darwin -profile formal
./scripts/project build -platform android -arch arm64 -profile development
./scripts/project build -platform windows -arch amd64 -profile formal
./scripts/project android-acceptance signing
./scripts/project export -platform android -arch arm64 -dir artifacts/builder-delivery
./scripts/project collect -dir artifacts/downloaded-builds
./scripts/project stage -dir deliverables/new-build -profile development -platform android
./scripts/project verify -dir deliverables/new-build
```

The development example ends at verification. Formal staging requires all nine installers from six builders on the same committed, clean source. Export each builder's installers and sanitized receipt into separate directories. Transfer those directories to an isolated inbox, then run `collect` on the staging host. Collection checks the complete batch before writing receipts. Each receipt filename, platform, architecture, source epoch, build ID and installer set must agree. Every installer is hashed on the receiving host. Keep unrelated files out of the inbox.

Supported build targets are `darwin/arm64`, `android/arm64`, `windows/amd64`, `windows/arm64`, `linux/amd64`, and `linux/arm64`. Linux builders must match the requested architecture. Formal Windows signing runs on the Windows builder; development cross-compilation remains available on the configured Mac.

## Build provenance and validation

A clean build ID has the form `0.1.20+<commit-prefix>`. Development source changes add a content-derived dirty suffix. The Rust executable embeds the ID, full source commit, profile and source epoch; the read-only `get_build_info` command returns these non-sensitive fields. Android versionCode is 1020. Build scripts pass these values through environment variables instead of editing product version files.

Build receipts are written only after successful packaging, native identity inspection and applicable signature verification. A source change during a build rejects the receipt. Receipts live under `audit/engineering/builds/<build-id>/`. Installer digests are rechecked during staging. Corresponding source is archived from the exact commit, and distributed document links point to that immutable commit.

A formal delivery has 25 payload files, including all nine installers, corresponding source, sanitized receipts, public verification files, notices and release notes. The manifest and checksum list each receive a detached signature. Staging rejects unexpected files and symlinks. A successful `verify` on an unsigned candidate confirms its payload hashes. Signing and publication have additional checks.

### Device evidence and release approval

Only after all six formal receipts are available, use a new empty staging directory on the signing host.

```sh
./scripts/project stage -profile formal -dir deliverables/candidate
./scripts/project verify -dir deliverables/candidate
./scripts/project review-template -dir deliverables/candidate
```

Keep `audit/engineering/reviews/<build-id>/` private. The template command creates `review.json` once, bound to the exact provenance digest, commit, destination and proposed version tag. It leaves all checks and approval unset. Preserve earlier evidence separately when restarting a failed review.

1. Follow the [device matrix](../PLANS.md) on isolated physical hardware. For each installer retain a redacted, nonempty report named after the full installer filename with `.report` appended, next to `review.json`. Include the package hash, OS version, architecture, date, measured outcomes, same-device baseline, duration, cycle count and any limitations. Exclude device identifiers, credentials, traffic and DNS history.
2. Enter the report's lowercase SHA-256, OS version, `physical` device type and RFC 3339 test time in that installer's entry. Mark a check true only when the report supports it. Include platform signing evidence where applicable. A cross-build, VM or emulator leaves the physical row open.
3. An authorized reviewer must inspect the actual reports, confirm the security assessment and rollback plan, and explicitly approve this exact candidate. Record their reviewer identifier, RFC 3339 approval time and publication decision. The tool validates coverage, dates and hashes. Human review establishes what happened on each device.
4. Run `./scripts/project review -dir deliverables/candidate`. Keep the reports and private review outside the upload directory. Never supply invented results to satisfy a check.

### Signing and publication order

After approval and before creating a new tag, the authorized signing operator can use `./scripts/project sign -dir deliverables/candidate`. The command requires the portfolio release check with CI enabled, regenerates the source archive and public documents for comparison, checks the pinned public verification material, runs the project checks and performs the full dependency audit. It signs the private review, public provenance and checksums using the existing protected release identity. Retain the private signature beside the review. Preserve any partial signature set for investigation before retrying.

Only after verifying the signatures and obtaining authorization for a new tag, create the exact version tag at the reviewed commit and push it through the approved repository workflow. Once CI succeeds, the authorized publisher can run `./scripts/project publish -dir deliverables/candidate`. Publication repeats the checks, verifies all three signatures and checks local and remote tag commits, including annotated tags. It permits the already verified version tag in the portfolio check. Existing published versions remain immutable. Preserve v0.1.17.

The publisher compares draft notes and every uploaded asset by name, state, size and SHA-256. A retry may upload missing files. Conflicts, duplicate releases, failed lookups and incomplete uploads stop publication. The private review and device reports stay on the signing host. Tag automation archives source and the SBOM in Actions.

## Formal signing configuration

A formal profile fails when required configuration is absent. It never falls back to development signing.

| Platform | Required configuration | Verification |
| --- | --- | --- |
| macOS | `OPENGODAI_MAC_SIGNING_IDENTITY`, `OPENGODAI_NOTARY_PROFILE` | Exact Developer ID Application name or 40-digit identity hash in Keychain, hardened-runtime signing, notarization, stapling and Gatekeeper assessment |
| Android | `OPENGODAI_ANDROID_KEYSTORE`, `OPENGODAI_ANDROID_KEY_ALIAS`, `OPENGODAI_ANDROID_STORE_PASSWORD`, `OPENGODAI_ANDROID_KEY_PASSWORD` | Explicit distribution alias, APK signature verification; debug certificate rejected for formal builds |
| Windows | `OPENGODAI_WINDOWS_CERT_SHA1`, `OPENGODAI_WINDOWS_TIMESTAMP_URL` | Certificate-store signing using SignTool, SHA-256 and RFC 3161 timestamp; Windows trust verification |
| Linux | Protected release signing key on the signing host | Detached signed provenance/checksums cover DEB and RPM payloads |

Secrets belong in the OS credential store or CI secret environment, never Git, command arguments or support messages. The macOS release key remains protected by Keychain. Existing signing keys are not regenerated.

The free local setup is available through `./scripts/project provision-signing` on the signing Mac. It provisions an Android RSA-3072 release identity and protects its unique password in Keychain. Private files are outside Git under `~/Library/Application Support/OpenGodAI Release Signing/` with private permissions. Public certificate fingerprints are committed under `legal/signing/`. Back up private identities and their Keychain credentials through protected offline storage; public certificates alone cannot recover a lost signing key.

`./scripts/project sign-android -apk INPUT.apk -out OUTPUT.apk` signs and verifies a direct-distribution APK against the committed identity for API 26–37. Formal Android builds run this step before recording final artifact hashes. On explicit user instruction, obsolete project key copies, Keychain credentials and signing lineage were removed; the package carries only the new distribution identity. A package signed with the old identity cannot be directly updated: export configuration before uninstalling and reinstalling. The shared Android SDK debug identity is not a project release identity. Release Gradle configurations never fall back to it. Local development release builds load the new signing identity when available; builders without credentials produce unsigned development outputs only. Formal builds require the configured identity.

Free preparation also creates and verifies an Apple CSR backed by a non-exportable Keychain key at `~/Library/Application Support/OpenGodAI Release Signing/developer-id.certSigningRequest`. A CSR is not an issued Developer ID certificate. This Mac still has no valid Developer ID/notary account, and Windows retains only its explicitly local self-signed certificate; neither is represented as publicly trusted. No paid accounts or certificates were purchased. Linux detached release signing continues to use the existing protected Ed25519 identity. The installed Mac application, helper and network connection remain untouched.

## State, IPC and parsing boundaries

- `src-tauri/src/app_state.rs` owns the shared application-state wrapper.
- `src-tauri/src/commands.rs` contains application IPC adapters; lifecycle/bootstrap remains in `lib.rs`.
- `engine/profiles.rs` owns profile validation and identity; `engine/runtime_config.rs` constructs the minimal core graph.
- `connection_control.rs` remains the single desktop connection-request controller.
- `crates/parser` owns offline share-link, Base64 and JSON parsing. It depends on no UI, filesystem or network runtime. Network downloads remain in the application importer adapter, supplied through an explicit callback when permitted.
- `src-tauri/ipc/commands.json` is the application command contract. Tauri AppManifest and explicit read/connection/configuration/system permissions restrict access to the local main window. The checker rejects uncontracted commands, stale permissions and remote-window capability expansion.

Removed unused Tor entry points, bundled-browser installation helper and obsolete history/clear-log IPC. The active browser isolation, traffic counters and privacy migration cleanup remain. Current original project code is AGPL-3.0-only; third-party MIT and other notices remain intact, and earlier grants are not retroactively revoked.

## Fuzzing and dependency audit

```sh
cargo install cargo-fuzz --version 0.13.2 --locked
rustup toolchain install nightly-2026-11-21 --profile minimal
./scripts/project fuzz -seconds 30

cargo install cargo-audit --version 0.23.0 --locked
go install golang.org/x/vuln/cmd/govulncheck@v1.9.0
./scripts/project audit-rust
./scripts/project audit-go-tools
./scripts/project audit-go
./scripts/project audit-android
./scripts/project audit
```

The three libFuzzer targets exercise offline import, lossless JSON export/reparse and routing-template/GeoData boundaries. Seed files use reserved fixture hosts and contain no real node credentials. Generated corpus growth is ignored by Git; crash reproducers remain in `fuzz/artifacts/`. Initial runs completed 1,777,270 and 1,818,598 executions without a crash. Boundary unit tests also exercise oversized inputs, nested JSON and refusal to follow a subscription returned by another subscription.

Use Go 1.27.5 for both Go modules. The source-only scan covers tools and its nested torbundle module. The full Go scan also checks five desktop Xray binaries against `upstream/core-pins.json` and extracts the Android ARM64 library from the archive pinned in `native/toolchain-lock.json`. Prepare the exact inputs in the paths listed in `tools/internal/engineering/goaudit.go` on the audit host. Missing files, pin changes, scanner errors, incomplete inventories and advisory matches block publication. A [govulncheck JSON stream](https://pkg.go.dev/golang.org/x/vuln/cmd/govulncheck) can contain findings even when the process exits successfully. Preserve symbol matches separately from module matches. Neither establishes exploitability on a particular device. The assessment requires the pinned govulncheck v1.9.0 config and, for source-mode scans, the SBOM go_version to be go1.27.5.

When a binary scan reports advisory matches, triage them with a source scan of the exact pinned source using the same Go version as the binary SBOM (`govulncheck -json ./...`), and keep symbol, package and module results separate. This source call graph is approximate: shared bodies such as `sync.Pool.Get` merge unrelated callers, and direct paths can still be missed. Read the cited function and the consuming product code before deciding impact. The runtime replaces every imported inbound with app-owned inbounds, so server-only paths such as the Hysteria masquerade handler are not exposed by a full-config import. Record the review, including unresolved items, in the ignored audit tree; the 2026-12-17 review is at `audit/core-advisories-20261217/report.md`. Do not replace the pinned official binary with a local build when an official release is missing without an explicit owner decision. For release 0.1.18, after the latest official release still lacked fixes, the owner authorized a dependency-only backport with Go 1.27.5. Release 0.1.19 applies the same rule to the official v26.12.22 source: the desktop cores change only pion/dtls, and Android uses the unmodified official library (see [the backport record](../upstream/SECURITY-BACKPORT.md)). All scans of the shipped cores returned zero. Replace the desktop backport with the next verified official XTLS release that contains the fix.

Cargo may report a failed yank lookup on stderr while returning success. In that specific case, verify every registry version and checksum against the [crates.io sparse index](https://doc.rust-lang.org/cargo/reference/registry-index.html). A failed index download is retried, then checked against the official crates.io per-version API at most once per second. A mismatched index record fails immediately. Retain the original diagnostics and count rechecked entries. Unknown errors, missing records, withdrawn versions and changed checksums fail the audit.

The Android check resolves the application runtime graph and submits Maven coordinates to OSV. The individual commands isolate failures. Only the combined `audit` command covers all three ecosystems in one run. Reports stay in the ignored audit directory. A passing source scan alone cannot authorize distribution.

In a disposable Linux builder with `dbus-run-session` and `gnome-keyring-daemon`, run `OPENGODAI_KEYRING_FIXTURE=isolated scripts/check_linux_secret_service.sh`. It creates fresh temporary XDG data/config/runtime directories and a D-Bus session, seeds a synthetic credential using the previously shipped registry backend, reads/updates it through the patched backend, then verifies/deletes it through the old backend. It never opens a desktop user's credential store. Temporary old-backend sources and outputs are deleted after the fixture; they are not product dependencies.

The initial audit found zero Rust vulnerability entries, seven Rust maintenance/unsound warnings, and 15 Android Jackson advisory matches across 88 resolved Maven modules. The remediation replaces the active chrono dependency with Jiff, retired paste with pastey, retired proc-macro-error with narrow syn-based diagnostics, and the deprecated D-Bus dependency chain with zbus 6.5. Since Tauri 2.13 the desktop graph uses glib 0.22, which contains the out-pointer safety fix, so the former glib and GTK macro patches are retired. See [exact source provenance and patches](../third_party/rust/README.md).

The user explicitly dropped Android 7 support: minimum SDK is now 26 (Android 8), with Jackson BOM 2.23.0 enforced across the application and Android library modules, including Tauri's bridge. Re-scanning 88 resolved Maven modules found zero OSV matches. The audit submits all local patches under their original registry identities using a separate scan-only lockfile; the build lock is unchanged. The Rust raw report retains one chrono warning for an upstream optional lock entry. It requires both feature-aware graph traversal and Cargo's all-target/all-feature inverse tree to prove it absent from actual builds. Unknown warnings, active advisories, altered local patches and unavailable scanners still fail. `./scripts/project audit-rust` provides the same assessment in CI without an Android SDK. Raw and assessed reports are kept separately under `audit/engineering/dependencies/`. See [Jackson compatibility](https://github.com/FasterXML/jackson/wiki/Jackson-Release-2.23) and [RustSec](https://rustsec.org/advisories/).

`.github/workflows/quality.yml` adds push/PR/manual/scheduled checks, isolated fuzzing and automatic Rust/Go advisory checks. Full Android resolution/OSV auditing runs through the unified command in an Android-configured builder. Workflow configuration is not evidence that a remote runner or account billing is available; local verification is recorded separately.

## Recovery and isolated tests

Desktop startup uses the same request queue as the UI and tray. Only an untouched launch with an explicitly enabled setting and a selected profile can connect. A newer request or pending cleanup takes priority. Legacy Windows and Linux preferences cannot enable newly added automatic behavior. On Windows the privileged supervisor can restart a previously healthy TUN after a crash with the original verified private snapshot. Retries are bounded, stop requests cancel the delay, and failed cleanup retains the recovery marker. Recovery uses the protected Windows record under an exclusive lock and may require another system consent prompt. Never infer Internet access from adapter readiness.

A verified connection is checked again while it is in use. Traffic totals raise the suspicion: ten seconds of sending without any reply, or a minute of use. Two unrelated services are then asked through the tunnel, twice, before a line counts as silent. The status always changes. A new core is requested only when the person enabled automatic reconnection or selected automatic line selection. The privileged supervisor replaces the core in place, so there is no new system prompt and an active network guard stays. Pauses between restarts grow from 30 seconds to five minutes. On Android the check runs once a minute while the screen is on, and the TUN stays open during the replacement.

Run `sh scripts/check_core.sh` after preparing the pinned host Xray and GeoData. Run `perl scripts/build_ui.pl` before the following offline browser checks. Both tests require local Chromium and use synthetic data.

```sh
cargo test --locked -p ai-free-vpn --lib -- --ignored --test-threads=1 real_chromium_emulation_offline built_ui_all_panels_and_languages_offline
```

For Android, select a dedicated disposable ARM64 emulator via `ANDROID_SERIAL`, verify its AVD identity and build the development APK. Run `./scripts/project android-acceptance` separately with `dns`, `signing`, `alignment`, `isolation` and `fixtures`. Verify that the APK digest remains fixed. The signing fixture checks the certificate and application contract. The build profile and physical-device qualification remain separate.

### Encrypted Android upgrade

Use a disposable AVD named `AI_Free_VPN_Android17_ARM64`. The fixture uninstalls the existing app and clears its data on that emulator. Prepare the test APK with `./scripts/project android-acceptance signing`. Confirm the prior APK against its official release digest and the candidate against its build receipt. Set `OLD_APK` and `NEW_APK` to their absolute paths.

```sh
OPENGODAI_ANDROID_STORAGE_FIXTURE=isolated sh scripts/mobile/android_storage_acceptance.sh \
  --encrypted "$ANDROID_SERIAL" "$OLD_APK" "$NEW_APK"
```

The preflight checks both packages against the current Android signing identity before altering the guest. The fixture seeds synthetic settings in the prior encrypted store, replaces the application, checks the node, DNS, encrypted files and platform capabilities, then force-stops and reopens the app for a second check. Record same-version replacement separately from a version increase. The plaintext fixture requires a compatible original signer. The public v0.1.13 APK has the retired identity and cannot serve as an in-place update source.

## Performance and power baselines

```sh
./scripts/project bench -samples 10 -ui -out audit/engineering/baseline.json
./scripts/project bench -samples 10 -baseline audit/engineering/reference.json -max-regression-percent 25
./scripts/project observe -pid 12345 -seconds 30
./scripts/project energy -seconds 30
```

`bench` launches only isolated official-core processes with loopback SOCKS and a blackhole outbound. It measures time to readiness, loopback SOCKS method negotiation, core RSS and process CPU time. It does not alter system routes or the running VPN, and does not measure external-node connection establishment. The optional shared-UI measurement runs built WASM in an isolated Chromium profile with synthetic IPC; it is not native Tauri shell startup.

The initial local ten-sample run observed medians of 11.379 ms for core readiness, 0.127 ms for loopback negotiation, 28.766 MiB core RSS and 0.015719 process CPU seconds per sample. These are an engineering fixture baseline, not universal performance guarantees. Shared-UI navigation-to-ready was 128.367 ms; browser process-tree RSS is a sum that may count shared pages repeatedly and must not be presented as installed Tauri-app memory use.

`observe` reads an existing process's RSS and ps CPU percentage without stopping or controlling it. Its scope excludes separately owned WebView/helper processes. It can sample the installed GUI while preserving the live connection.

`energy` collects macOS whole-system CPU package power using powermetrics in a separately authorized session. It does not equate CPU time with energy or attribute whole-system power to one application. Missing permissions/hardware produce an explicit unavailable report. This environment's first power attempt lacked authorization; no battery-consumption result is claimed. Repeat controlled idle/load windows with the same power source, display and background workload before interpreting energy differences.

Baseline regression checks compare explicit same-host references and median thresholds. Capture a controlled reference after warm-up and use repeated runs; runtime/architecture/CPU-count mismatch is rejected. Android physical-device energy, full native-shell startup and external-node connection timing still require isolated platform acceptance environments.

Formal macOS/Windows signing first validates the original core against the committed `upstream/core-pins.json`. OS signing changes the executable digest, so the approved signed digest is compiled into that formal build's supervisor. The bundle must retain that exact signed executable. Development builds ignore signed-pin overrides; runtime user manifests still cannot authorize arbitrary replacement cores. The build restores its original upstream cache after packaging. This preserves the existing helper trust model without disabling checksum verification. Actual notarized/certificate-store signing remains unexercised until the required identities are provisioned.

## Routing and comparable HTTP latency

Only mainland China is offered as a built-in regional preset. It uses the already bundled `geosite:cn` / `geoip:cn`, keeps the user's proxy DNS, and requires no extra installer resource or network download. Other country presets are not included. The routing page can also add ordinary direct rules for mainland China, Iran and Russia: these are the only regions the bundled geodata covers, and the core refuses to start when a rule names any other. A generic custom-template adapter remains available through the existing routing clipboard import. It validates the complete supported structure before downloading, preserves ordered AND/OR conditions, maps a single selected entry and rejects unsupported multi-entry or rule fields instead of dropping them. Every enabled unconditional direct-domain rule can select the tagged direct resolver only where no earlier enabled non-direct domain rule could match the candidate; an earlier non-direct rule without domain conditions conservatively blocks all later candidates. Unknown or ambiguous matcher overlaps (including ext-domain/ext-site) are excluded conservatively. Conditional direct rules (IP/port/network) never select it. This keeps domain-scoped DNS aligned with ordered routing instead of leaking a proxied name to the direct resolver.

GeoData declared by a user-imported template is downloaded only when the person imports the template, updates the data, applies a preset or saves a rule that needs a missing file, over certificate-verified HTTPS, and stored under content-derived SHA-256 names. The configuration and IPC retain compact references, never expanded country lists. Limits are 32 MiB per asset, 64 MiB per import/session, eight resources and a 128 MiB persistent managed cache. Saved presets pin their resources; saving network settings removes unreferenced managed cache/runtime copies. Network configuration is committed only after official Xray validation. Failed downloads/validation leave the current network settings unchanged. "Update geodata" fetches every address again. Rules move to the new files only when all files arrived, still have the categories in use, and the core accepts the result. No periodic network polling or usage history is introduced. One download runs at a time; its progress is held in memory and it can be cancelled. Export carries dependency URLs and hashes; changed remote bytes are rejected rather than silently substituted.

Desktop supervisors permit only flat `route-<sha256>.dat` names, read owner-checked files, verify their complete hashes, enforce aggregate limits and copy immutable data into their private session alongside the independently verified official core. Android validates private app-directory containment, names, lengths and streamed hashes before choosing the native asset directory. Neither path accepts arbitrary external files. These resources are local data, not bundled installer content or executable updates.

All displayed HTTP latency uses the same endpoint and contract: one warm-up followed by the median of three bounded, complete zero-byte responses through the application's SOCKS path with remote DNS. The active selected node uses the same measurement/cache as the home metric; connection revisions invalidate the cache. Node probes use at most two isolated cores, support cancellation, and never change the selected node or TUN. Measurements have timestamps and expire from the list after 30 seconds. HTTP RTT is not ICMP ping and naturally changes with endpoint/load/path; equal labels do not promise identical readings taken at different times.

Behavioral references reviewed: [Vole](https://github.com/YuanDevTeam/Vole) for bounded runtime work, cancellation and isolated health checks, and [Routing](https://github.com/YuanDevTeam/Routing) for ordered routing, domain-scoped direct DNS and declared data dependencies. The adapter/runtime implementation is independently authored; neither repository's core, source, defaults, branding or dependency tree is vendored. Official Xray remains the only protocol core. Existing full Xray graphs retain their supported balancers/chains. Additional Vole protocols and Mihomo YAML compatibility are not claimed; they cannot be obtained by changing the dependency name.

The client policy forbids advertisements, runtime logging, telemetry reporting and promotional content. `check` blocks known reporting/advertising SDKs and persistent/upload behavior in local traffic counters. The model no longer exposes dormant log fields/levels. Home latency polling reads local cached results only; external measurement is initiated by explicit refresh/all-node actions, apart from necessary connection availability verification. Current counters remain bounded in memory and are cleared on disconnect.

### Statistics of the current session

The Statistics page is filled from memory only. Nothing is written to disk and everything is cleared when the connection ends.

- Speeds, totals and bytes per way out come from the core's own outbound counters, sampled every two seconds (90 samples kept).
- Used rules and contacted hosts come from the per-rule `webhook` of the official core. The application attaches its own receiver to every rule with a random token per start: a loopback TCP listener on desktop, a private Unix socket on Android. At most 1000 hosts are counted.
- A `webhook` contained in an imported configuration is removed before the core starts, because it would report visited hosts to a third party.
- Hosts and rules are counted by connections. The core gives no bytes or open-connection counts per host or rule, so none are shown.
- When the routing has no closing rule (for example `IPIfNonMatch` with the proxy as default), connections that match no rule are not announced and the page says that its counts are incomplete. A catch-all rule is not added for this, because it would change routing.

### Final exit

A second node can stand behind the selected one (`engine/exit.rs`). In the generated graph the exit takes the tag `proxy`, so every rule keeps its meaning, and it dials through the outbound tagged `first-hop`: the selected node, or the loopback into the automatic pool.

- There is no fallback. If either hop does not answer, the connection fails. If the exit node is deleted, nothing connects until another one is chosen or the exit is turned off.
- The address of the exit is passed on as it is and looked up by the first hop. It is left out of the local endpoint resolution and out of the macOS network guard.
- Only a single node can be the exit: no automatic entry, no complete configuration, no node with a chain of its own, no WireGuard. Transports and masks that open sockets by themselves are refused, and so is another spelling of a field name, because the core ignores case and such a field could dial past the first hop. A complete configuration as the selected node is never chained.
- The exit keeps no socket options of its own; separate download addresses and the lookup for Encrypted Client Hello also go through the first hop. The first hop always lets UDP port 443 through, because all it carries is the exit: H3 and mKCP travel in datagrams, and a Shadowsocks exit sends the datagrams of applications as such. An HTTP proxy carries none. For H3 and mKCP exits it is refused or left out of the pool; a Shadowsocks or SOCKS exit behind one works for TCP only.
- Behind an automatic pool the exit does not multiplex, because one shared connection would stay on a dead line.
- On Linux and Android the core copies straight between sockets as soon as every outbound on the way allows it. With two of them, such as Vision in front of another hop or of the dialer for TLS fragments, bytes still wait between the two and downloads arrive damaged. Whenever an outbound dials through another one, with or without a final exit, the local proxy entrance therefore carries a mask that changes nothing and keeps the core from copying (`exit::settle`). A node alone keeps the fast copy. Check this again with every core update.
- Selecting the exit itself uses it directly, and an automatic pool leaves it out. The same server imported from a second source counts as the same node, also when its settings are written in the core's other form.
- A pool judges its lines by the detection service, not by whether they reach the exit. It asks again only every one to ten minutes, so leaving a silent line quickly depends on the check of the connection in use, whatever the exit is. The latency check in the node list dials every node directly, the exit included.
- After a subscription update the selection and the exit follow a line whose parameters changed by the name the provider gave it, if that name was and is unique. When the selected node disappears, another node that leads to the exit takes its place, first from the same subscription. If there is none, nothing is selected and the person is asked: the exit itself or a complete configuration would drop a hop without a word.
- While the guard keeps the network closed, the exit cannot be changed, just as another node cannot be chosen: only the person releases the guard (`Snapshot::held`). The large button on the home page does what its label says: it tries the connection again while the notice about the guard is shown, whose own button releases it, and it disconnects, which releases the guard too, while a line comes back.
- On Android a new choice of node or exit removes the stored session first, so always-on cannot start the former one.

### Backup file

`backup.rs` writes one text file (`.ogvpn`, at most 4 MiB like every import): a JSON head with the format name, the version and the Argon2id settings, and the content, compressed and then encrypted with ChaCha20-Poly1305. The head is authenticated with the content. A checksum over both tells a damaged file from a wrong password; it protects nothing. The settings travel with the file; a reader refuses more than 256 MiB of memory, ten passes or four lanes, and stops unpacking at 24 MiB. The password is never stored. A file from a later application version is refused, because this version would drop settings it does not know.

The content holds nodes, subscription sources, network settings, routing presets, language, theme and the virtual device. Runtime state, measurements, caches and downloaded GeoData are left out. A restore passes the checks an import passes, and names, protocols and places shown for a node are read from its configuration again. It then replaces all files under one encrypted journal (`storage.rs`), reads them back with the reader of a start, and only then commits, so a restore that is interrupted or that the next start would refuse is undone.

- Rules, DNS addresses and doubled lines that older versions stored pass (`network::validate_stored`); only a changed entry has to be corrected. A start uses the same check, so it never refuses what an older version saved.
- Options that one of the two systems does not have stay as they are on this device, and so does the mode when the file comes from a phone. Starting at login and connecting at the start are always kept, because a file cannot agree to them.
- Rules whose GeoData is missing stay switched on. Switched off, they would route differently. A connection answers `E_ROUTE_ASSET_ABSENT` until the data is downloaded or the person switches the rules off. Nodes, latency checks and other settings are judged without those rules. Applying a preset or switching a rule on takes the provider's present file, not the one the backup was made with. The core always runs with the data it was checked with, also in the local proxy mode.
- Nothing connects by itself. On Android the stored session of the former node is removed first, so always-on cannot start it.

### Subscriptions

A connection does not hold an update back. `import_subscription` compares what the connection is made of before and after the update (`Store::in_use`: the choice, the node or the lines of its pool, and the exit). If the update would change that, nothing is stored, the source keeps its nodes and its plan, and it is asked again after the connection has ended, once for every connection that uses the line. This is not a failure of the source. On Android the core that carries the connection cannot judge other configurations meanwhile, so single nodes are judged when a connection starts.

Every source has a plan of its own. One choice sets the plan of all of them. A source added later takes the plan the others share, or the last choice for all when they differ. A plan counts from the last update, so an overdue source is updated at once. The scheduler takes one source at a time, two seconds apart while more are due, and does nothing while a connection starts or stops. A source that failed is tried again after five minutes, then at doubling intervals up to six hours, and at once when a connection has come up, because its server may only be reachable that way. A result that cannot be stored, for example on a full disk, pauses its source in the same steps. On computers the first look comes half a minute after the start, so a connection that starts with the application comes first. On Android it runs only while the application is on the screen, and it looks at once when the application is shown again.

On Android the core judges new lines before they are stored, until it accepts one. A line it refuses, such as one with a retired cipher, does not keep the others away: a pool leaves it out, and the connection says so when somebody chooses it by hand. A pool numbers its lines before the refused ones are taken out. A connection on Android outlives the interface, and one that starts again finds the names by these numbers.

### Transfers

Subscription downloads and GeoData use `transfer.rs`. Each transfer runs on its own thread and the caller waits no longer than the deadline, because a name lookup or a certificate check can block without a limit of its own. A subscription download ends within 30 seconds and GeoData within 15 minutes, plus one second for every 16 KiB that arrived, so a slow line can finish and an endless trickle cannot. Without data, subscriptions end after 25 seconds and GeoData after 20. GeoData also ends when cancelled. The deadline covers the download. Storing the result waits for another update and for the core's check, which is stopped after a minute.

On Android the Java half of `rustls-platform-verifier` is our own `CertificateVerifier.kt`. It asks the platform's trust manager as other apps do, accepts an OCSP answer only when the server delivers it, and never uses the network. The library published with the crate downloads revocation lists inside the handshake: a list server that stays silent blocks the connection without end, and one that cannot be reached makes a valid certificate count as revoked. Certificate authorities installed by the user are not accepted. Android 17 asks for transparency timestamps; those in the certificate or in the delivered OCSP answer count, those sent only in a TLS extension do not reach the class, and such a server is refused. The Gradle build stops when the crate version changes, until the class has been compared with it again.

## 0.1.16 release distribution

The user requested all four platforms in v0.1.16. All nine installers identify the same clean product source ec2ddb697ba925720f980795c197d1aa8dcb0614. Android and Linux use formal build receipts. macOS uses ad-hoc signing without Developer ID/notarization; Windows uses the existing local self-signed identity, not publicly trusted Authenticode. They are explicitly identified as local-distribution builds, never represented as complete formal signing. The full formal-delivery gate above remains unchanged. Subsequent test-only and download-document updates do not change these installers.

Release provenance records each builder profile and signing state, including hashes before and after local Windows signing. The source archive identifies the exact product build. A draft receives all installers, corresponding source, legal documents, public verification material and signed provenance/checksums. Every remote asset digest and size is compared before publication. Existing published releases and tags are not replaced. Android acceptance is emulator-only; Linux DEB installation/GUI covers ARM64 natively and x64 through Rosetta, with RPM metadata-only checks. Windows cross-compilation/package verification does not establish Windows runtime acceptance.

### Installed Linux package checks

Use a clean checkout with umask 0022 and the pinned tools. The Linux build reads DEB and RPM payloads with dpkg-deb, rpm and rpm2archive before issuing a receipt. A DEB control archive may contain only control and md5sums; maintainer scripts are rejected. Every RPM scriptlet body and interpreter program must be empty except the exact reviewed post-remove script; its program is also required to be (none). Tauri replaces the bundle marker in each packaged executable. The verifier allows exactly that change and compares the other packaged resources with their pins or tracked source files. A group-writable checkout or cached executable can fail this check. Rebuild in a fresh workspace and keep the rejected receipt or diagnostics.

Use disposable guests with only loopback available for runtime checks. Compare the installer SHA-256 with the development receipt before installation. Verify the installed package with dpkg or rpm. As an ordinary guest user run the following with a local Go cache or a test binary built from the same revision.

```sh
export OPENGODAI_PACKAGE_FIXTURE=isolated
(cd tools && go test -count=1 -v ./internal/engineering -run '^TestInstalledLinuxProxy$')
bash scripts/check_linux_startup.sh /tmp/freevpn-startup
```

The first check exercises the installed supervisor with a synthetic SOCKS listener and a blackhole outbound. It covers cancellation, unexpected core exit, parent loss and 100 start/handshake/stop cycles. The second requires Xvfb, ImageMagick, D-Bus and GNOME Keyring. It checks encrypted migration and reopen in private XDG directories. Inspect both screenshots. Remove the package, verify the program, resources, launcher and icons are gone, then repeat RPM removal with an unrelated sentinel in a resource directory. Verify that the sentinel survives. Keep these results separate from GUI-driven TUN, device and Internet acceptance.