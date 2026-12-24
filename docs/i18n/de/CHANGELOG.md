# Änderungen

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

© 2026 OpenGodAI · Kontaktadresse: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## Aktuelle Funktionen

Funktionen hängen von installierter Version und Systemunterstützung ab.

- Verbindung: Knoten und Abonnements gemeinsam verwalten, mit Import, Suche und Gruppen. Alle Abonnements lassen sich mit einem Klick oder nach Zeitplan aktualisieren. Am Desktop können Sie die Latenz aller Knoten mit einem Klick prüfen. Ein zweiter Knoten kann als finaler Ausgang dienen.
- Statistik: Geschwindigkeit, Datenverkehr je Leitung, angewendete Regeln und kontaktierte Domains der aktuellen Sitzung, nur im Arbeitsspeicher und beim Trennen gelöscht.
- Arbeitsbereich: Netzwerkdiagnose und virtueller Browser.
- Einstellungen: Netzwerk, DNS, Routing, Designs und neun Sprachen; Produktinformationen, Updates und Datenschutz sind zusammengefasst. Daten lassen sich in einer passwortverschlüsselten Datei sichern und wiederherstellen.
- Länder- und Regionsflaggen behalten ihre Originalproportionen. Ei und Taube lassen sich ohne Verbindungsaktion verschieben.
- Knoten über das Desktopsymbol wechseln; Grün zeigt eine erfolgreich geprüfte Verbindung des aktuellen Knotens an.

## 0.1.20 · 2026-12-25

0.1.20 enthält alles seit 0.1.18:

- Finaler Ausgang: Wählen Sie einen zweiten Knoten als Ausgang. Der Datenverkehr geht zuerst zum gewählten Knoten und erreicht Websites vom finalen Ausgang aus.
- Sichern und Wiederherstellen: Knoten, Abonnements, Einstellungen und Routingregeln in einer passwortverschlüsselten Datei speichern und auf einem anderen Gerät wiederherstellen.
- Statistik: Geschwindigkeit, Datenverkehr je Leitung, angewendete Regeln und kontaktierte Domains der aktuellen Sitzung, nur im Arbeitsspeicher und beim Trennen gelöscht.
- Routingregeln: Regionen mit direkter Verbindung hinzufügen (Festlandchina, Iran, Russland). Importierte Geodaten lassen sich aktualisieren, mit Fortschrittsanzeige und Abbruch.
- Automatische Auswahl: Link-Abonnements mit mehreren Leitungen erhalten in der Knotenliste einen Eintrag dieses Namens. Wählen Sie ihn, um die Leitung mit der geringsten Latenz zu nutzen und die genutzte Leitung zu sehen. Bei vorhandenen Abonnements erscheint er nach einer Aktualisierung.
- Abo-Aktualisierung: Alle Abonnements mit einem Klick aktualisieren oder einen gemeinsamen automatischen Zeitplan festlegen (unter Android bei geöffneter App). Abonnements lassen sich auch während der Verbindung hinzufügen und aktualisieren.
- Stabilere Verbindungen: Antwortet eine Leitung nicht mehr, erscheint ein Hinweis; mit automatischer Wiederverbindung oder Auswahl stellt sich die Verbindung selbst wieder her.
- Behoben: Abo-Aktualisierungen unter Android, die in manchen Netzen fehlschlugen oder nicht endeten; ein macOS-Notausschalter, der nicht startete; verlorene Zahlengenauigkeit beim JSON-Export; eine gewählte Leitung, die nach einer Abo-Aktualisierung wechselte.
- Oberfläche: App-Symbol auf schwarzem Grund, automatische Konfiguration des Anbieters an erster Stelle der Knotenliste, lesbare Fehlermeldungen in neun Sprachen, überarbeitete Einstellungen und Telefonansicht.

| Betriebssystem | Installationspaket |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[Passenden Download wählen](README.md) · [Datenschutz](PRIVACY.md) · [Sicherheit und Prüfung](SECURITY.md) · [Quellcode und Lizenz](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)
