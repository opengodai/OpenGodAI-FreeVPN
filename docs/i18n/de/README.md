<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

Plattformübergreifender VPN-Client mit Rust, Tauri, Leptos und offiziellem Xray-core. Die Oberfläche unterstützt die hier aufgeführten neun Sprachen.

**0.1.13** · [Passenden Download wählen](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

Repository und GitHub-Veröffentlichungen sind privat. Downloads erfordern ein berechtigtes GitHub-Konto.

## Passenden Download wählen

| Betriebssystem | Prozessor | Installationspaket | Prüfumfang |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Mit dem Befehlssatz der M5-Familie kompatibel; echte Verbindungen auf M5 Max geprüft. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Deklariertes Minimum: Android 7.0 mit 64-Bit-ARM64-System. Emulatorprüfungen bestanden; physische Geräte noch nicht abgenommen. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Erstellt, signiert und Architektur geprüft; Laufzeitprüfung auf Windows-Geräten steht aus. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Erstellt, signiert und Architektur geprüft; Laufzeitprüfung auf Windows-Geräten steht aus. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB unter Ubuntu 24.04 geprüft; RPM-Installation und Start unter Fedora 45 geprüft. Echter VPN-Tunnel noch zu prüfen. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB unter Ubuntu 24.04 geprüft; RPM-Installation und Start unter Fedora 45 geprüft. Echter VPN-Tunnel noch zu prüfen. |

Das Mac-Paket zielt auf apple-m5 und wird von M5, M5 Pro, M5 Max und M5 Ultra gemeinsam verwendet. M5-Max im Dateinamen bezeichnet den ursprünglichen Testrechner; nicht jedes Modell wurde physisch geprüft. Andere Chips einschließlich M1–M4 sind nicht zugesichert. Kein Intel-Mac-Paket. Keine installierbare iOS-/iPadOS-Version. Linux bietet DEB und RPM ohne AppImage; RPM benötigt mindestens glibc 2.39 und unter anderem WebKitGTK 4.1. Nicht alle RPM-Distributionen sind geprüft.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Installation und Aktualisierung

**macOS:** DMG öffnen oder ZIP entpacken und die App nach Programme kopieren. Erstinstallation oder Änderungen am App-Code erfordern die Genehmigung für den eingeschränkten VPN-Helfer; spätere Verbindungen benötigen keine wiederholte Passworteingabe. Die aktuelle Signatur ist nicht notarisiert; Systemhinweise sind möglich.

**Android:** ARM64-APK installieren und Installationsquelle sowie VPN-Berechtigung bestätigen. Für Updates dieselbe App-ID und einen kompatiblen Signierer verwenden; nicht vorher deinstallieren oder Daten löschen.

**Windows:** x64- oder ARM64-Installationsprogramm wählen. Das lokale selbstsignierte Zertifikat kann SmartScreen- und Berechtigungsabfragen auslösen.

**Linux:** Je nach Distribution und Prozessor genau einen der folgenden Befehle verwenden. Grafische Desktopumgebung und deklarierte Abhängigkeiten sind erforderlich.

```sh
# x64
sudo apt install ./OpenGodAI-FreeVPN-Linux-x64.deb
# ARM64
sudo apt install ./OpenGodAI-FreeVPN-Linux-arm64.deb

# RPM: x64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-x64.rpm
# RPM: ARM64
sudo dnf install ./OpenGodAI-FreeVPN-Linux-arm64.rpm
```

## Verbindung herstellen

1. Eigene oder berechtigte Knoten im Arbeitsbereich importieren oder einen Abonnement-Link hinzufügen.
2. Einen Knoten auswählen, um sich zu verbinden. Ei oder Taube antippen, um zu verbinden oder zu trennen. Ein Knotenwechsel trennt die Verbindung und baut sie neu auf.
3. Android-Zurück behandelt zuerst Tastatur, Dialoge und ungespeicherte Änderungen, dann die übergeordnete Seite. Auf der Startseite wechselt die App in den Hintergrund.

Keine vorinstallierten Knoten und kein integrierter Mitgliedschaftskauf oder Zahlungsdienst. Preise und Gerätelimits bestimmt der Anbieter.

## Bildschirmaufnahmen

Nativer Linux-ARM64-Start sowie Android-Emulatoransichten für Knoten und Komponentenupdates aus der Abnahme von 0.1.13. Vereinfachtes Chinesisch, ohne Kundendaten. Kein Nachweis für Windows oder andere Geräte.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Bildschirmaufnahmen · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Bildschirmaufnahmen · Android"></p>

## Datenschutz

Keine Werbung, Werbe-SDKs, Nutzungstelemetrie oder automatischen Absturz-Uploads. Kein gespeicherter Verlauf für besuchte Seiten, DNS-Abfragen, Xray-Protokolle, Verbindungsereignisse oder Verkehrssitzungen. Protokollierung ist deaktiviert; aktuelle Zähler und begrenzte Diagramme bleiben im Arbeitsspeicher und werden beim Trennen gelöscht.

Importierte Konfigurationen, Abonnements, Einstellungen, Sicherheitsschlüssel und notwendiger Wiederherstellungszustand bleiben erhalten. Updates entfernen bekannte alte Protokolle, garantieren aber keine Löschung aus SSDs oder Sicherungen. Jedes Gerät speichert seine eigene Konfiguration.

Abonnements, DNS, VPN-Knoten, Verbindungsprüfungen, Diagnosen und Updates kontaktieren ihre jeweiligen Dienste. Betriebssystem und externe Anbieter haben eigene Datenschutzregeln. Für diese Implementierung liegt kein unabhängiges No-Logs-Audit vor. Externe Konten, Bestellungen und Zahlungen unterliegen den Regeln ihrer Anbieter.

[Datenschutz](../../../docs/i18n/de/PRIVACY.md)

## Sicherheit und Prüfung

Veröffentlichte Dateien haben SHA-256-Prüflisten und Ed25519-OpenPGP-Signaturen. Den Schlüsselfingerabdruck über einen vertrauenswürdigen Kanal prüfen, anschließend Haupt- und Ergänzungsliste im vollständigen Downloadverzeichnis prüfen. Ein zusammen mit der Datei geladener Schlüssel schafft kein unabhängiges Vertrauen. Android behält seinen APK-Signierer; Mac verwendet nicht notarisierte Ad-hoc-Signierung; Windows selbstsigniertes Authenticode ohne öffentliche CA; Linux wird durch die signierten Listen abgedeckt.

Eingeschränkte native IPC, CSP, Konfigurationsprüfung und ein getrennter Berechtigungshelfer begrenzen Zugriffe. Komponenten werden über TLS und offizielle SHA-256-Werte geprüft; Betriebssystem und Upstream bleiben Vertrauensgrundlagen. Quellcode und Signaturen verhindern nicht jede Änderung oder Neuverpackung. Kein unabhängiges Sicherheitsaudit. Private Schlüssel werden verschlüsselt außerhalb des Repositorys gespeichert und nicht ausgeliefert.

[Sicherheit und Prüfung](../../../docs/i18n/de/SECURITY.md)

## Quellcode und Lizenz

Eigene Änderungen seit 0.1.12 stehen unter AGPL-3.0-only; frühere MIT-Rechte und Hinweise Dritter bleiben bestehen. Zu jedem Binärpaket sind zugehöriger Quellcode, Lizenzen und Prüfdateien mitzuliefern. Ein privates Repository hebt die Open-Source-Rechte der Empfänger nicht auf.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Quellcode und Lizenz](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Änderungen](../../../docs/i18n/de/CHANGELOG.md)

## Rückmeldung

Über einen berechtigten privaten Kanal Betriebssystem, Architektur, App-Version und Fehlercode melden. Keine Passwörter, vollständigen Abonnement-Links, Knotenzugangsdaten oder privaten Schlüssel senden.

[Build- und Entwicklungsanleitung](../../../docs/DEVELOPMENT.md)
