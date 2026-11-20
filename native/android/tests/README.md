# Android checks

OpenGodAI FreeVPN is independently developed and maintained by [OpenGodAI (@opengodai)](https://github.com/opengodai).

The current ARM64 APK is linked from the download guide. The developer confirmed physical-device acceptance for **0.1.13**. Automated checks use a separate emulator environment and do not establish physical-device acceptance for later changes.

| Command | Coverage |
| --- | --- |
| `scripts/mobile/android_acceptance.sh alignment` | Headers, search, page alignment and back navigation |
| `scripts/mobile/android_acceptance.sh navigation` | Subscription navigation |
| `scripts/mobile/android_acceptance.sh icon` | App icons |
| `scripts/mobile/android_acceptance.sh fixtures` | Isolated application regression checks |
| `scripts/mobile/android_acceptance.sh isolation` | Engine interruption, large requests, cancellation and connection state |
| `OPENGODAI_ANDROID_LIFECYCLE_FIXTURE=isolated scripts/mobile/android_lifecycle_acceptance.sh` | UI process exit and restoration in the dedicated emulator |

[Downloads and nine-language guides](../../../README.md) · [Release notes](../../../CHANGELOG.md) · [Privacy policy](../../../PRIVACY.md)
