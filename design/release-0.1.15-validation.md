# Release 0.1.15 validation

Internal engineering record, 2026-11-21.

The release aligns the four supported platforms and adds complete privacy, copyright, developer and terms documents in all nine interface languages. Documentation is generated from the shared product and language catalogs. iOS, Intel Mac and AppImage remain outside this release.

- Backend and model: 111 tests passed; 8 external-environment tests ignored.
- Shared UI: desktop/mobile layouts, nine languages, light/dark themes, navigation, forms, flags, dragging and complete legal pages passed.
- macOS ARM64: release bundle and signatures verified, installed application reports 0.1.15, selected tunnel reached connected/ready with verified connectivity; HTTPS returned 200. Existing user configuration retained.
- Windows x64 and ARM64: complete NSIS installers generated and signatures verified; PE architecture checked. No Windows runtime or physical-device acceptance is claimed.
- Linux x64 and ARM64: DEB/RPM payload and architecture checked; installed DEB applications started under isolated graphical sessions. RPM digests and release signatures verified. This does not establish acceptance on every desktop distribution.
- Android ARM64: release APK built; emulator alignment suite (6 tests) and complete legal-page suite (1 test) passed. Screenshots use an isolated documentation-only fixture. Earlier physical-device acceptance of 0.1.13 does not establish physical-device acceptance of 0.1.15.

Release delivery includes the exact tagged source, license notices, public verification material and signed SHA-256 checksums. Unchanged repository files are included in the complete snapshot requested by the maintainer; previous history is retained.

## Android compressed package replacement

The Android installer was rebuilt with Gradle native-library compression enabled, retaining versionName 0.1.15, versionCode 1015 and the existing signing certificate. Its size decreased from 55,842,467 to 26,911,331 bytes (53.3 to 25.7 MiB; 51.8% reduction). Both native libraries are byte-identical after extraction; APK alignment and v2 signature checks passed. Android extracts the compressed libraries during installation.

The compressed APK successfully replaced the original package using an in-place emulator install. Native engine loading, large-request cancellation, engine-death recovery, VPN consent, local SOCKS handshake, traffic counters and disconnect passed the three-test isolation suite. The complete legal-document test also passed. These are emulator checks, not new physical-device acceptance or a live external-node connectivity test.

Only the Android installer, corresponding source archive, release notes, manifest and signed checksum files are replaced in the existing 0.1.15 release. Other platform installers retain their original hashes. The version tag is updated to the replacement source commit so the automatic source downloads and supplied archive include the compression setting; previous source commits remain in history.
