# Development

OpenGodAI FreeVPN is independently developed and maintained by [OpenGodAI (@opengodai)](https://github.com/opengodai).

© 2026 OpenGodAI · [Developer statement](../AUTHORS.md) · [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

[Downloads and nine-language guides](../README.md) · [Release notes](../CHANGELOG.md)

## Build entry points

| Platform | Command |
| --- | --- |
| macOS ARM64 (Apple Silicon) | `perl scripts/build_macos.pl` |
| Windows x64 | `scripts/build_windows.sh x64` |
| Windows ARM64 | `scripts/build_windows.sh arm64` |
| Linux ARM64 / x64 | `cargo tauri build --bundles deb,rpm --config src-tauri/tauri.linux.conf.json` on the matching architecture |
| Android ARM64 | `scripts/mobile/android_apk.sh` |

Use the repository's pinned toolchain configuration. Keep published installation files unchanged when updating documentation.

Current source navigation uses one Nodes and subscriptions entry under Connection, with shared node and subscription tabs. Settings combines application updates, product information and GitHub into one About and updates entry; Workbench contains diagnostics and extension tools. Settings search opens matching subpages directly and returns to the preserved query. Language is configured inside Appearance and language. Application updates open the fixed GitHub releases page for complete platform installers; there is no component scheduler, component-update IPC or dynamic core selection. Legacy downloaded files are preserved but ignored. Published package versions remain those listed in `docs/product.json` until a new release is made.

The macOS distribution build targets generic ARM64 for Apple Silicon (M1–M5 families), with macOS 13.0 as the minimum required by the bundled core. It does not target the build host's CPU. Local builds and CI share the same entry point and validate every bundled Mach-O executable. Inherited Rust flags are rejected to prevent accidental chip-specific builds. Builds and architecture checks do not replace device testing on each supported generation.

The macOS 0.1.18 distribution uses portable ARM64 packages. Historical 0.1.13 M5-specific downloads remain archived with their original names; their binaries are not relabeled as portable packages.

## Documentation

Update `docs/i18n/catalog.json`, then run:

```sh
cd tools
go run ./cmd/docs -root ..
go run ./cmd/docs -root .. -check
go run ./cmd/presentation-check -root .. -remote
```

Customer documents use the same nine languages as the application. Showcase images follow the order Connection, Workbench, Settings.

Repository presentation is defined in `docs/product.json`. The presentation check verifies About, homepage, topics, release descriptions, download availability and local document links.

Navigation review (2026-11-20): historical Workbench node/subscription/import actions are preserved under Connection (combined resource entry and the add action), rather than duplicated. Workbench exposes diagnostics, live session traffic and the virtual browser. Historical logging and standalone component update entries remain intentionally removed. Every child retains its owning primary destination and back route. The v2RayTun screenshot review informed grouped rows, trailing actions and separation of routing, tunnel and application behavior; it adds no copied assets or unsupported switches.

Flags use pinned local SVG assets (web/flags/SOURCE, artwork provenance in NOTICE), shared by node rows, details, the current route and the nine-language selector. The language list supports keyboard navigation, Escape, outside click and native Back; flag images do not depend on emoji fonts or theme colors.

Shared UI contract: navigation labels use concise nouns, actions use verbs, and all nine catalogs are synchronized. Search containers own focus styling; nested inputs have no independent outline. The lifecycle control uses pointer capture with a movement threshold, never dispatches connect/disconnect on a drag, stays inside the usable workspace and survives egg/dove state changes. Native tray node items use original-proportion flags, retain profile identity and use the same connection controller as the main UI.

Windows x64/ARM64, Linux x64/ARM64 and Android ARM64 package this same UI and flag set. Desktop tray selection is distinct from connection health: a green indicator requires the current selected node, a connected tunnel and successful connection verification, without an outstanding error. Android retains system VPN consent, foreground service and native Back behavior; it does not expose a desktop tray. Run `scripts/mobile/android_acceptance.sh alignment` on an isolated emulator to check the shared controls, original flag loading, developer details, touch drag, safe areas and navigation. Linux installers are limited to DEB and RPM. Desktop artifact CI validates bundled icons and core files in both Linux formats.

Connection preflight checks run before cleanup and profile selection, so a conflicting system VPN cannot trigger restoration of an old session's DNS/routes. Live Mac checks must be explicitly authorized before temporarily switching another active VPN, and must restore the original connection afterwards.

## Engineering entry point

Use `./scripts/project` for build provenance, signing checks, staging, verification, auditing, fuzzing and performance baselines. See [the engineering workflow](ENGINEERING.md) for commands, signing prerequisites and measured verification limits. The entry point preserves the installed application and current live connection.

Node-list alignment (2026-12-07): search includes alias, city, country code, group, protocol and transport. Original order, alias, protocol and newest valid latency sorting are presentation-only; failed, expired and unmeasured results stay after usable latency results. The list reports visible/total counts and an explicit no-match state. Existing Android probe capability limits remain unchanged. The nine-language catalog contains all controls.
