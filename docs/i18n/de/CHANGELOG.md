# Änderungen

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

## 0.1.13 · 2026-11-20

Plattformerweiterung: Windows ARM64 und Linux-RPM für ARM64/x64 ergänzt; Anleitungen in neun Sprachen, Einzelentwickler-Nennung und Bilder vereinheitlicht. Installierter Mac und bestehende Pakete bleiben unverändert.

| Betriebssystem | Installationspaket | Prüfumfang |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Erstellt, signiert und Architektur geprüft; Laufzeitprüfung auf Windows-Geräten steht aus. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB unter Ubuntu 24.04 geprüft; RPM-Installation und Start unter Fedora 45 geprüft. Echter VPN-Tunnel noch zu prüfen. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB unter Ubuntu 24.04 geprüft; RPM-Installation und Start unter Fedora 45 geprüft. Echter VPN-Tunnel noch zu prüfen. |

Das Mac-Paket zielt auf apple-m5 und wird von M5, M5 Pro, M5 Max und M5 Ultra gemeinsam verwendet. M5-Max im Dateinamen bezeichnet den ursprünglichen Testrechner; nicht jedes Modell wurde physisch geprüft. Andere Chips einschließlich M1–M4 sind nicht zugesichert. Kein Intel-Mac-Paket. Keine installierbare iOS-/iPadOS-Version. Linux bietet DEB und RPM ohne AppImage; RPM benötigt mindestens glibc 2.39 und unter anderem WebKitGTK 4.1. Nicht alle RPM-Distributionen sind geprüft.

Veröffentlichte Dateien haben SHA-256-Prüflisten und Ed25519-OpenPGP-Signaturen. Den Schlüsselfingerabdruck über einen vertrauenswürdigen Kanal prüfen, anschließend Haupt- und Ergänzungsliste im vollständigen Downloadverzeichnis prüfen. Ein zusammen mit der Datei geladener Schlüssel schafft kein unabhängiges Vertrauen. Android behält seinen APK-Signierer; Mac verwendet nicht notarisierte Ad-hoc-Signierung; Windows selbstsigniertes Authenticode ohne öffentliche CA; Linux wird durch die signierten Listen abgedeckt.

[Passenden Download wählen](README.md) · [Datenschutz](PRIVACY.md) · [Sicherheit und Prüfung](SECURITY.md) · [Quellcode und Lizenz](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)
