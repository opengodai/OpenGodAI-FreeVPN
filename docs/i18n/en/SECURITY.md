# Security and verification

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

Release files have SHA-256 manifests and Ed25519 OpenPGP signatures. Verify the public-key fingerprint through a trusted channel, then verify the main and supplemental manifests in the complete release directory. Downloading a key beside a binary does not establish independent trust. Android retains its APK signer; Mac uses unnotarized ad-hoc signing; Windows uses self-signed Authenticode without public CA trust; Linux packages are covered by the release manifest signatures.

```text
29B7C42691EC31F7B444B386FE6CE9E95925240A
```

```sh
gpg --import release-key.asc
gpg --fingerprint 29B7C42691EC31F7B444B386FE6CE9E95925240A
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
gpg --verify SHA256SUMS-platforms.txt.asc SHA256SUMS-platforms.txt
sha256sum --check SHA256SUMS.txt
sha256sum --check SHA256SUMS-platforms.txt
# macOS
shasum -a 256 --check SHA256SUMS.txt
shasum -a 256 --check SHA256SUMS-platforms.txt

# RPM
sudo rpm --import release-key.asc
rpm -Kv OpenGodAI-FreeVPN-Linux-arm64.rpm
rpm -Kv OpenGodAI-FreeVPN-Linux-x64.rpm
```

The app uses constrained native IPC, CSP, configuration validation and a separate privilege helper. Components are checked over TLS with official SHA-256 hashes, while OS and upstream trust remain necessary. Source availability and signatures cannot prevent every modification, crack or repackaging. No independent security audit has been completed. Private keys are encrypted outside the repository and never shipped.

The Mac helper is root-owned and authorizes only fixed start/network-recovery entry points. It checks the running GUI's code-signing hash and caller ownership, without saving an administrator password. App-code changes require a helper update. Deleting the app does not remove this authorization; an administrator should remove the following helper and rule when retiring it.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Use an authorized private channel and include OS version, device architecture, app version and error code. Do not send passwords, complete subscription links, node credentials or private keys.

[Privacy policy](PRIVACY.md) · [Choose your download](README.md)
