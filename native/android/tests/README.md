# Android checks

OpenGodAI FreeVPN is independently developed and maintained by [OpenGodAI (@opengodai)](https://github.com/opengodai).

The current ARM64 APK is linked from the download guide. The developer confirmed physical-device acceptance for **0.1.13**. Automated checks use a separate emulator environment and do not establish physical-device acceptance for later changes.

| Command | Coverage |
| --- | --- |
| `scripts/mobile/android_acceptance.sh alignment` | Headers, search focus, flags, developer details, touch dragging, safe areas, page hierarchy and native Back |
| `scripts/mobile/android_acceptance.sh legal` | Complete privacy policy, terms and developer statement, effective date, contact details and return navigation |
| `scripts/mobile/android_acceptance.sh showcase` | Three current screenshots using an isolated emulator and a documentation-only node, without connecting |
| `scripts/mobile/android_acceptance.sh navigation` | Subscription navigation |
| `scripts/mobile/android_acceptance.sh icon` | App icons |
| `scripts/mobile/android_acceptance.sh fixtures` | Isolated application regression checks |
| `scripts/mobile/android_acceptance.sh isolation` | Engine interruption, large requests, cancellation and connection state |
| `OPENGODAI_ANDROID_LIFECYCLE_FIXTURE=isolated scripts/mobile/android_lifecycle_acceptance.sh` | UI process exit and restoration in the dedicated emulator |

[Downloads and nine-language guides](../../../README.md) · [Release notes](../../../CHANGELOG.md) · [Privacy policy](../../../PRIVACY.md)

© 2026 OpenGodAI · [Developer statement](../../../AUTHORS.md) · [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

`./scripts/mobile/android_acceptance.sh engineering` checks embedded build identity, the active IPC contract, native-process isolation and complete legal documents in the isolated emulator.
