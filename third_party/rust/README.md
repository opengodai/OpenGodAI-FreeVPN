# Reviewed compatibility patches

These are copies of the listed crates.io source archives, with narrow changes needed by the existing Tauri 2 / GTK3 and Leptos 0.8 APIs. `upstream.json` records the original archive SHA-256 and the complete modified tree SHA-256. `patches/` shows each change against that archive. Upstream versions and notices are retained; no version was changed to evade an advisory. The project's original additions, including the syntax-diagnostic adapters, are AGPL-3.0-only.

| Packages | Change |
| --- | --- |
| Leptos, reactive_graph, reactive_stores, tachys, either_of | Replace the retired `paste` macro dependency with maintained `pastey` 0.2.3 under the existing import name. |
| glib 0.18.5 | Backport the mutable C out-pointer fix from [gtk-rs-core #1343](https://github.com/gtk-rs/gtk-rs-core/pull/1343), addressing RUSTSEC-2024-0429 while retaining GTK3 ABI compatibility. |
| glib-macros, gtk3-macros | Remove both retired proc-macro-error branches. Narrow local adapters use maintained `syn::Error` diagnostics, catch only explicit syntax-abort markers and propagate unexpected panics. |
| tauri-plugin-single-instance | Adapt its existing D-Bus service to zbus 6.5's async/infallible-builder API. The same service names, callback and lifetime lock are retained. |
| zbus-secret-service-keyring-store | Use zbus 6.5 and upstream secret-service 6.0.0-rc.1, whose zbus 6 port currently has no stable release. Preserve the existing Secret Service backend, attributes, encrypted sessions and keyring API. This explicit RC dependency needs continued acceptance testing and replacement with a compatible stable release when available. |

`scripts/project check` and both audit commands reject changed source trees or unrecorded workspace patches. The glib regression is also executed with release optimizations on Linux. Review and regenerate provenance only after intentionally reviewing a patch; do not update hashes merely to silence the checker.

Cargo audit normally omits path dependencies. The unified audit creates a separate scan-only lockfile with every vendored package's original registry identity and archive checksum, so future upstream advisories remain visible. It never modifies the build lockfile or changes a version number. The raw report therefore includes the known glib advisory; its assessment names the backport and verifies its exact source tree. The remaining chrono lock entry belongs to an unused optional serde_with feature. Its raw warning also remains in the report; acceptance requires both optional-feature-aware graph traversal and Cargo's all-platform, all-features inverse tree to show that it is not compiled. Enabling that feature makes the audit fail. Unknown advisories and scanner failures continue to block publication; there are no advisory ignore rules.
