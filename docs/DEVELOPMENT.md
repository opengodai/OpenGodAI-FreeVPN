# Development

OpenGodAI FreeVPN is independently developed and maintained by [OpenGodAI (@opengodai)](https://github.com/opengodai).

[Downloads and nine-language guides](../README.md) · [Release notes](../CHANGELOG.md)

## Build entry points

| Platform | Command |
| --- | --- |
| Windows x64 | `scripts/build_windows.sh x64` |
| Windows ARM64 | `scripts/build_windows.sh arm64` |
| Linux ARM64 / x64 | `cargo tauri build --bundles deb,rpm --config src-tauri/tauri.linux.conf.json` on the matching architecture |
| Android ARM64 | `scripts/mobile/android_apk.sh` |

Use the repository's pinned toolchain configuration. Keep published installation files unchanged when updating documentation.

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
