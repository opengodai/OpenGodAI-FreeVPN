# Windows TUN supervisor

OpenGodAI FreeVPN is independently developed and maintained by OpenGodAI ([](https://github.com/opengodai)) as a sole developer. Release 0.1.13 provides Windows x64 and native ARM64 installers. Both payload architectures, official core/Wintun resources and signatures must be checked separately; neither build is a substitute for Windows device acceptance. Device downloads and current compatibility limits are listed in the [main README](../../README.md).

Windows installers have local self-signed Authenticode signing and is covered by the signed release checksum manifest. This does not establish public CA or SmartScreen trust. Native Windows runtime acceptance remains pending; see [SECURITY.md](../../SECURITY.md).

The Windows x64 and ARM64 implementation is in `src-tauri/src/helper_windows.rs`, selected by `helper.rs`. It uses the official Xray executable and the signed Wintun DLL shipped in XTLS's Windows release ZIP. No packet-processing code or Wintun driver has been rewritten.

The helper checks an elevated token, opens the real GUI process handle, and validates ownership and DACLs on the GUI's configuration/status files. File handles reject reparse points and hard links and deny concurrent writes/deletion. Administrator snapshots are stored under the system-known ProgramData directory with a protected ACL owned by Administrators and restricted to Administrators/SYSTEM. Both binary hashes are pinned in source and must agree with `manifest.json` (`version`, `sha256`, `wintunSha256`). The child runs a verified copy with an explicit minimal environment, protected working directory, and a private console.

The process starts suspended, joins a `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` job, and only then resumes. Normal disconnection sends `CTRL_BREAK_EVENT` to the child's process group. Go documents that this becomes `os.Interrupt`, which Xray handles by closing the server. A bounded job termination is the fallback. The retained parent process handle detects GUI exit without PID-reuse ambiguity.

A protected recovery journal records interface state before startup. Cleanup is restricted to this app's named adapter/LUID: routes, addresses, and DNS. Original enabled WeakHostSend values are also restored because official Xray may temporarily disable that setting on a physical outbound interface. Normal Xray shutdown remains the primary cleanup path; journal recovery covers forced termination and the next launch after supervisor failure. Forced termination is reported as an error, not as a normal successful disconnect. Changes to interfaces introduced after the startup snapshot cannot be reconstructed from that snapshot, so abrupt termination recovery should be verified on a real machine with adapter changes.

Connected state requires the real adapter, both IPv4 and IPv6 default routes, and a live Xray process. It does not imply Internet reachability.

## Verification status

- Official x64/ARM64 release ZIP SHA-256 values verified against XTLS release metadata.
- Bundled DLL bytes independently match the official Wintun 0.14.1 signed distribution.
- Rust cross-target compilation completed for Windows x64 and ARM64.
- No Windows machine was available: UAC, DACL behavior, console events, actual adapter lifecycle, and connection/recovery behavior have **not** been runtime-validated.
- No node/network connectivity test was run and no installed VPN was changed.

Sources: [Go Windows signals](https://pkg.go.dev/os/signal#hdr-Windows), [official Xray v26.11.9](https://github.com/XTLS/Xray-core/releases/tag/v26.11.9), [Wintun signed distribution](https://www.wintun.net/). The DLL distribution license is retained in `native/licenses/Wintun-prebuilt-license.txt` and must ship with the Windows application (`LICENSE-Wintun` from the official Xray ZIP is identical).
