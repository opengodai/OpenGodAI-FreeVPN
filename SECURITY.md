# Security and release verification

Release files have SHA-256 hashes covered by an Ed25519 OpenPGP detached signature. Verify the trusted public-key fingerprint independently before accepting the key. A key downloaded beside a binary is not by itself an independent trust anchor. The initial fingerprint is:

`29B7C42691EC31F7B444B386FE6CE9E95925240A`

```sh
gpg --import release-key.asc
gpg --fingerprint 29B7C42691EC31F7B444B386FE6CE9E95925240A
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
sha256sum --check SHA256SUMS.txt
# macOS: shasum -a 256 --check SHA256SUMS.txt
```

Android retains its existing APK signing identity. macOS uses free ad-hoc signing, which verifies bundle integrity but does not establish an Apple Developer ID or notarization. Windows installers use a free local self-signed Authenticode certificate. This is not a publicly trusted CA certificate and does not suppress SmartScreen or administrator prompts. Do not install it as a system-wide trusted root. Linux packages are covered by the detached release signature. Private release keys are encrypted outside the repository; their passphrase is stored in this Mac's Keychain and passed to signing tools over stdin.

The client applies least privilege: constrained native IPC, current-user local control socket, privileged tunnel operations separated from the UI, web CSP, strict import validation and verified official component hashes over TLS. Component hashes from the same upstream release do not protect against a compromised upstream account. Native trust boundaries still include the OS, VPN nodes and upstream dependencies. “Zero trust” describes an engineering direction, not a claim that these dependencies cease to exist or that every security scenario has been audited.

Open source permits inspection, modification and recompilation. Signatures help recipients detect unauthorized release changes; they cannot stop every crack, copying or repackaging. Modified distributions must follow AGPL-3.0-only and third-party licenses. No DRM, source-obfuscation promise or incompatible restriction is added.

Report vulnerabilities through the private repository's security/contact channels. Never attach node credentials or private keys.

## macOS connection authorization

The first setup installs a root-owned, signature-verified copy of this application under `/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app`. A sudoers rule authorizes only this user's two fixed helper entry points: start the validated VPN supervisor and restore its network state. It grants no general shell, arbitrary executable, SETENV or GUI-as-root access. Each request checks the running GUI's kernel code-signing hash against the installed helper and binds the sudo caller to the GUI owner. Core/config/data checks remain enforced inside the privileged supervisor. Subsequent connect/disconnect requests use noninteractive authorization. Application code changes require revalidating/replacing the helper once; passwords are never retained by the client. Removing the application does not automatically remove this authorization; uninstall the helper bundle and `/private/etc/sudoers.d/opengodai-freevpn` as administrator when retiring the client.
