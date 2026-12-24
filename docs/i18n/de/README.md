<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

Ein VPN-Client für verschiedene Geräte mit neun Oberflächensprachen.

**0.1.20** · [Passenden Download wählen](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

Installationsdateien, zugehöriger Quellcode und Prüfdateien liegen auf der GitHub-Release-Seite.

## Aktuelle Funktionen

Funktionen hängen von installierter Version und Systemunterstützung ab.

- Verbindung: Knoten und Abonnements gemeinsam verwalten, mit Import, Suche und Gruppen. Alle Abonnements lassen sich mit einem Klick oder nach Zeitplan aktualisieren. Am Desktop können Sie die Latenz aller Knoten mit einem Klick prüfen. Ein zweiter Knoten kann als finaler Ausgang dienen.
- Statistik: Geschwindigkeit, Datenverkehr je Leitung, angewendete Regeln und kontaktierte Domains der aktuellen Sitzung, nur im Arbeitsspeicher und beim Trennen gelöscht.
- Arbeitsbereich: Netzwerkdiagnose und virtueller Browser.
- Einstellungen: Netzwerk, DNS, Routing, Designs und neun Sprachen; Produktinformationen, Updates und Datenschutz sind zusammengefasst. Daten lassen sich in einer passwortverschlüsselten Datei sichern und wiederherstellen.
- Länder- und Regionsflaggen behalten ihre Originalproportionen. Ei und Taube lassen sich ohne Verbindungsaktion verschieben.
- Knoten über das Desktopsymbol wechseln; Grün zeigt eine erfolgreich geprüfte Verbindung des aktuellen Knotens an.

## Passenden Download wählen

| Betriebssystem | Prozessor | Version | Installationspaket |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.20 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.20 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Prüfen Sie vor der Installation Betriebssystem, Prozessor und Versionsanforderungen.

## Installation und Aktualisierung

**macOS:** macOS 13.0+ · DMG öffnen oder ZIP entpacken und die App in den Programme-Ordner verschieben.

**Android:** Android 8.0+ · Die ARM64-APK installieren und den Systemhinweisen zur Installation und VPN-Berechtigung folgen. Ab Version 0.1.16 lässt sich die App direkt aktualisieren. Version 0.1.15 und älter verwenden eine andere Signatur: Konfiguration exportieren, App deinstallieren und neu installieren.

**Windows:** Das passende x64- oder ARM64-Installationsprogramm auswählen und den Installationsschritten folgen.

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

1. Eigene oder berechtigte Knoten importieren oder einen Abonnement-Link des Anbieters hinzufügen.
2. Einen Knoten auswählen, um sich zu verbinden. Ei oder Taube antippen, um zu verbinden oder zu trennen. Ein Knotenwechsel trennt die Verbindung und baut sie neu auf.
3. Android-Zurück behandelt zuerst Tastatur, Dialoge und ungespeicherte Änderungen, dann die übergeordnete Seite. Auf der Startseite wechselt die App in den Hintergrund.

Keine vorinstallierten Knoten und kein integrierter Mitgliedschaftskauf oder Zahlungsdienst. Preise und Gerätelimits bestimmt der Anbieter.

## Bildschirmaufnahmen

0.1.20 · Verbindung · Arbeitsbereich · Einstellungen

<table><tr><th>Verbindung</th><th>Arbeitsbereich</th><th>Einstellungen</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Verbindung"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Arbeitsbereich"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Einstellungen"></td></tr></table>

## Datenschutz

Keine Werbung oder Nutzungstelemetrie. Die VPN-Ebene speichert keine Surf- oder DNS-Protokolle; Browserdaten, notwendige Anfragen und Löschung erläutert die Datenschutzrichtlinie.

Jedes Gerät speichert die für die Nutzung benötigten Knoten, Abonnements und Einstellungen.

Für die Datenverarbeitung durch Knoten-, Abonnement-, DNS- und andere externe Dienste gelten deren Datenschutzrichtlinien.

[Datenschutz](../../../docs/i18n/de/PRIVACY.md)

## Quellcode und Lizenz

Der eigene Projektcode steht unter AGPL-3.0-only. Drittkomponenten behalten ihre jeweiligen Lizenzen und Hinweise. Binärpaketen liegen zugehöriger Quellcode, Lizenzen und Prüfdateien bei.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Quellcode und Lizenz](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Änderungen](../../../docs/i18n/de/CHANGELOG.md)

## Rückmeldung

Schreiben Sie an die unten stehende Adresse und nennen Sie Betriebssystem, Architektur, App-Version und Fehlercode. Senden Sie keine Passwörter, vollständigen Abonnement-Links, Knotenzugangsdaten oder privaten Schlüssel.

Kontaktadresse: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Entwicklererklärung](../../../docs/i18n/de/AUTHORS.md) · [Nutzungsbedingungen](../../../docs/i18n/de/TERMS.md)
