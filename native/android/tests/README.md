# Android checks

OpenGodAI FreeVPN is independently developed and maintained by [OpenGodAI (@opengodai)](https://github.com/opengodai).

Version **0.1.13** provides an ARM64 APK. Physical-device acceptance has been confirmed by the developer. Automated checks use a separate emulator environment.

| Command | Coverage |
| --- | --- |
| `scripts/mobile/android_acceptance.sh alignment` | Headers, search, page alignment and back navigation |
| `scripts/mobile/android_acceptance.sh navigation` | Subscription navigation |
| `scripts/mobile/android_acceptance.sh icon` | App icons |
| `scripts/mobile/android_acceptance.sh fixtures` | Isolated application regression checks |

[Downloads and nine-language guides](../../../README.md) · [Release notes](../../../CHANGELOG.md) · [Privacy policy](../../../PRIVACY.md)
