# Datenschutz

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

**OpenGodAI FreeVPN 0.1.20** · [Passenden Download wählen](README.md)

Gültig ab: 2026-12-25

## 1. Geltung und Verantwortlicher

Diese Richtlinie gilt für den OpenGodAI-FreeVPN-Client. OpenGodAI (@opengodai) pflegt die Software unabhängig und bearbeitet Nachrichten an OpenGodAI@gmail.com. Der Client betreibt keine Knoten und bietet weder Konten, Zahlungen noch Cloud-Synchronisierung.

## 2. Lokale Daten und Zwecke

Knotenadressen, Zugangsdaten, Abonnement-URLs, DNS und Routing dienen gewählten Verbindungen. Sprache, Design und Browserpräferenzen personalisieren die Anwendung. Verbindungszustand, Adresscache und Wiederherstellungsdaten ermöglichen Betrieb und sicheres Beenden. Zähler und Testergebnisse dienen der Sitzung; die VPN-Ebene speichert keine Surf-, DNS-Abfrage- oder historischen Verkehrsprotokolle.

Während der Verbindung zeigt die Statistikseite die in dieser Sitzung kontaktierten Domains oder Adressen, die angewendeten Regeln und die Zahl der Verbindungen. Diese Angaben liegen nur im Arbeitsspeicher Ihres Geräts, werden beim Trennen gelöscht und weder in eine Datei geschrieben noch an Dritte gesendet.

Eine Sicherungsdatei entsteht nur, wenn Sie sie exportieren. Sie wird am gewählten Ort gespeichert, mit Ihrem Passwort verschlüsselt und enthält Knotenzugangsdaten und Abonnement-Links. Die App speichert dieses Passwort nicht und lädt die Datei nicht hoch.

## 3. Netzwerkanfragen

Die Startseite liest nur lokal gespeicherte Latenzwerte und kontaktiert keinen Testdienst regelmäßig. Manuelles Aktualisieren oder Prüfen aller Knoten startet Messungen. Beim Verbinden bleibt die notwendige Erreichbarkeitsprüfung aktiv.

Beim Verbinden wird die Erreichbarkeit geprüft. Latenz-, Geschwindigkeits- und IP-Diagnosen kontaktieren Testdienste. Knoten, DNS, Abonnements, Cloudflare-Tests, proxycheck.io-Abfragen und GitHub-Downloads können Quell-/Ausgangs-IP, Zeitpunkt und angeforderte Inhalte erhalten. Aktivierte automatische Verbindungen, Wiederverbindungen und Abonnementpläne lösen entsprechende Anfragen aus. Knotennamen können vor dem Tunnelaufbau aufgelöst werden. Ist die automatische Auswahl gewählt und verbunden, kontaktiert der Client den Cloudflare-Testdienst regelmäßig über bis zu 32 Verbindungen dieses Abonnements, um deren Latenz zu vergleichen. Während eine Verbindung genutzt wird, kontaktiert der Client außerdem regelmäßig den Cloudflare-Testdienst über den Tunnel und bei ausbleibender Antwort GitHub, um die Leitung zu prüfen.

Der Client enthält keine Werbung, Laufzeitprotokollierung, Telemetrieübermittlung oder Werbeinhalte. Öffentliche Regeldaten werden nur geladen, wenn Sie eigene Regeln importieren, aktualisieren oder wieder einschalten. Das geschieht nur bei getrennter Verbindung und direkt beim in den Regeln genannten Server; dieser erhält Ihre IP-Adresse, den Zeitpunkt und die angeforderte Datei. Der Cache speichert diese Daten und Prüfinformationen, keinen Browser- oder Nutzungsverlauf. Eine vollständige Konfiguration eines Anbieters kann eigene Prüfungen enthalten: Während der Verbindung kontaktieren ihre Leitungen regelmäßig die vom Anbieter festgelegte Adresse. Notwendige Konfiguration, Netzwerk-Wiederherstellung und kurzzeitige Messwerte werden lokal verarbeitet.

## 4. Berechtigungen und Browserdaten

VPN-, Benachrichtigungs- und Hintergrundberechtigungen dienen Tunnel und Status. Dateien, Zwischenablage, Kamera und Galerie dienen selbst ausgelösten Importen/Scans ohne Inhaltsübermittlung an den Entwickler. Webseiten im virtuellen Browser können Cookies, Cache und Seitenspeicher anlegen. Desktop-Browserdaten können lokal bleiben; Android bereinigt beim Sitzungsende. Diese Daten fallen nicht unter die VPN-Protokollfreiheit und lassen sich über Browser-/Webseitenfunktionen entfernen.

## 5. Daten beim Entwickler

Keine Werbung oder Nutzungstelemetrie; Zugangsdaten, Abonnements, Surfverhalten und Diagnosen werden nicht automatisch übermittelt. E-Mail-/GitHub-Rückmeldungen enthalten Kontaktdaten und freiwillig bereitgestellte Inhalte zur Bearbeitung der Anfrage. Entfernen Sie Passwörter, Tokens und private Schlüssel.

## 6. Speicherung und Löschung

Einstellungen bleiben bis zur Änderung/Löschung. Laufzeitdaten werden nach dem Vorgang bereinigt; notwendiger Wiederherstellungszustand bleibt bis zum Abschluss. Knotenlöschung entfernt keine Browserdaten, Exporte, Sicherungen oder E-Mails. Deinstallation kann Anwendungsdaten und sicheren Systemspeicher zurücklassen: zunächst trennen und Netzwerk wiederherstellen, danach System-/Browserwerkzeuge nutzen. Supportnachrichten werden nach Erledigung gelöscht, soweit nicht mehr erforderlich oder gesetzlich aufzubewahren.

## 7. Auswahl und Rechte

Anbieter wählen, Konfigurationen/Abonnements ändern oder löschen, Zeitpläne deaktivieren, optionale Berechtigungen widerrufen oder Nutzung beenden. Gesetzlich vorgesehene Auskunft, Berichtigung und Löschung tatsächlich vorliegender Rückmeldungen können per E-Mail beantragt werden. Nicht übermittelte Gerätedaten sind dem Entwickler unzugänglich. Eine Beschwerde bei der zuständigen Datenschutzbehörde bleibt möglich.

## 8. Dritte und Auslandsverarbeitung

Knoten-, DNS-, Abonnement- und Webseitenanbieter verarbeiten Daten eigenständig, gegebenenfalls im Ausland; der Client garantiert deren Praktiken nicht. Richtlinien: [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/), [Google-E-Mail](https://policies.google.com/privacy). Sonstige Dienste unterliegen den Richtlinien Ihrer Anbieter. Mit einem finalen Ausgang läuft der Datenverkehr über die Anbieter beider Knoten.

## 9. Änderungen

Aktualisierungen tragen ein Gültigkeitsdatum und begleiten Repository und Installationspakete. Neue Zwecke und gesetzlich notwendige Informationen/Autorisierungen sind vor einer Verarbeitungsänderung zu behandeln; bloße Weiternutzung ersetzt keine erforderliche Einwilligung.


Kontaktadresse: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Sicherheit und Prüfung](SECURITY.md) · [Nutzungsbedingungen](TERMS.md) · [Entwicklererklärung](AUTHORS.md)
