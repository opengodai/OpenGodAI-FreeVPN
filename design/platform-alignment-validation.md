# Platform alignment validation

Internal engineering record, 2026-11-21. Development build: 0.1.14.

All supported installers embed the shared Leptos UI, bundled original-proportion country/region SVGs and approved dove assets. Connection owns nodes and subscriptions; Settings owns network, routing, appearance, and About and updates. About includes OpenGodAI, © 2026 OpenGodAI and OpenGodAI@gmail.com. Updates open the GitHub installer releases page.

Native behavior remains platform-specific: desktop systems expose the node tray menu, while Android uses system VPN consent, its foreground service, safe areas and native Back navigation. Selection is neutral; the desktop tray shows a green indicator only for the current connected and verified node. A conflicting system VPN is checked before profile selection or network restoration. Unknown regions use a vector globe instead of an emoji glyph or an invented flag.

| Target | Validation scope |
| --- | --- |
| macOS ARM64 | Native build, signature and architecture checks, local installation, authorized live TUN connection, HTTPS 200 and independent connection verification; disconnect cleared restoration state. |
| Windows x64 / ARM64 | Cross-compiled PE applications and NSIS installers; machine types checked. Native Windows runtime acceptance remains outstanding. |
| Linux ARM64 | DEB/RPM builds in the existing Ubuntu ARM64 VM container; icons and core payload checked, DEB installed, RPM digests checked and installed GUI started under Xvfb. |
| Linux x64 | Equivalent DEB/RPM payload and startup checks in an x64 Ubuntu container running through Rosetta; physical x64 device acceptance remains outstanding. |
| Android ARM64 | Release APK built; API 36 ARM64 emulator checks cover shared controls, complete flag loading, developer details, actual touch drag without connection changes, node header, navigation, native Back/drafts, contrast and safe areas. New physical-device acceptance remains outstanding. |

The shared offline UI check covers desktop/mobile dimensions, dark/light themes and all nine languages. The native controller suite also checks that a conflicting VPN cannot initiate cleanup or change the selected node, and that an unverified, mismatched or failed connection cannot show green. Current route text uses the primary text color for readability; the secondary node count retains the visual hierarchy.

Local delivery directory: `deliverables/platform-alignment-development/`, with SHA-256 checksums. Installers remain development artifacts and are not automatically published as a new GitHub release. No iOS, Intel Mac or AppImage target was added. Account-limited GitHub Actions were replaced by local Linux validation for this run.
