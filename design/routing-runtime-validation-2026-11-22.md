# Routing resources and HTTP measurement

Product version: 0.1.16. The installed macOS application, helper, live connection and user profiles are outside this change.

## Implemented scope

Only mainland China is built in. Its two rules reuse the existing official-core GeoSite/GeoIP assets, preserve the configured remote DNS, and run with `IPIfNonMatch`. No other country preset or second core is shipped. Custom templates can declare their own HTTPS GeoData resources through the existing clipboard import. Neither external repository is vendored.

| Behavioral reference | Existing/new implementation in this stack |
| --- | --- |
| Vole bounded client work and cancellation | Latest-request connection controller retained; isolated node measurements limited to two concurrent cores, cancelled/stale results rejected. |
| Comparable health measurements | Shared warm-up plus three-sample median HTTP RTT for home, selected-node list and speed diagnostics; timestamped results and 30-second list expiry. No ICMP or fabricated ping claim. |
| Routing ordered regional rules | Strict Rust template adapter; explicit action mapping, supported-condition preservation, unsupported fields/multiple entry nodes rejected. |
| Domain-scoped direct DNS | Direct-domain rules select a tagged direct resolver; no general local-DNS fallback. IP/port/network-only rules cannot select it. |
| GeoData resource management | On-demand HTTPS, immutable SHA-256 identities, bounded private cache, saved-preset pins and cleanup; compact runtime references. |
| Runtime graph extensions | Existing official Xray full graphs and capability validation retained. No claimed Mihomo/YAML or additional protocol compatibility from this change. |

## Verification

- Rust unit/boundary tests cover malformed GeoData lengths, missing categories, unknown fields, unsupported actions/entry counts, resource digest/path restrictions, cache reuse and preservation of preset/current data during cleanup.
- The shared HTTP sampler is tested against controlled delayed responses: cold setup and one outlier must not become the reported median. Existing SOCKS tests verify remote DNS and zero-byte request semantics.
- Public mainland-China template/data is fetched only by an explicitly ignored acceptance test, validated by the actual bundled official Xray executable with an isolated configuration, and checked against the privileged TUN configuration boundary. Only two compact rules are generated.
- Offline UI acceptance covers nine languages, existing application panels, cancellation and expiration of stale measurement fixtures. No live user connection is used.
- Android Kotlin bridges and Windows cross targets are compiled; compilation is not physical-device acceptance. Routing/GeoData fuzzing is offline, bounded and cannot call a network downloader.

## Packaging and resource boundaries

No new registry package version is introduced. The parser uses existing serde/SHA-256 dependencies; protobuf fixture generation is a development-only dependency. The existing packaged `.dat` files are reused, with no enhanced list added to an APK or desktop bundle. Optional user imports remain separate public-data cache files: 32 MiB per resource, 64 MiB per import/session, eight resources, 96 MiB persistent cache. Desktop privileged configuration size limits remain unchanged. Native supervisors check file ownership, names, content hashes and aggregate limits before copying private session snapshots; Android checks app-directory containment and streamed hashes. Official core trust checks remain separate from user-controlled routing data.

References: https://github.com/YuanDevTeam/Vole and https://github.com/YuanDevTeam/Routing . Their public behavior/format documentation informed independently authored code; no source, branding, configuration defaults or dependency tree was imported. Product source remains AGPL-3.0-only and existing third-party notices remain intact.
