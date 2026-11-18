# Android release acceptance

`scripts/mobile/android_acceptance.sh fixtures` runs ten isolated emulator checks,
including the actual visible paste/scan buttons, a URI clipboard item, file/gallery
imports, subscription/Keystore/AI fixtures, real OS TUN/stats and nine-page layout.
It also checks the actual installed adaptive icon: transparent background, dove
occupancy, nine tail colors, and the notification bitmap. No live node is
contacted by these checks.

For full camera decode, launch the ARM64 emulator with:

```sh
emulator -avd AI_Free_VPN_ARM64 -camera-back imagefile:/absolute/project/native/android/tests/assets/camera-feed.png
scripts/mobile/android_acceptance.sh camera-fixture
```

`camera-feed.png` contains the same reserved documentation-address QR as `qr.png`,
padded and positioned for the emulator image source's sensor crop. The test clicks
the real scan button, opens the native camera, decodes preview frames, waits for
the Activity result, and verifies profile creation and sheet closure. This is an
emulated camera stream, not a physical phone optics test.

`akl-iad` remains a separate, explicit live-node mode with privately supplied
credentials. It must never be included in default fixture discovery. Only AKL
and IAD are authorized; do not probe LAX.
