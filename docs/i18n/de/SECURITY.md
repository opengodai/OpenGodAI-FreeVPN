# Sicherheit und Prüfung

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Von **[OpenGodAI (@opengodai)](https://github.com/opengodai)** als einzelnem Entwickler unabhängig entwickelt und gepflegt. Rechte und Lizenzen fremder Komponenten bleiben erhalten.

Veröffentlichte Dateien haben SHA-256-Prüflisten und Ed25519-OpenPGP-Signaturen. Den Schlüsselfingerabdruck über einen vertrauenswürdigen Kanal prüfen, anschließend Haupt- und Ergänzungsliste im vollständigen Downloadverzeichnis prüfen. Ein zusammen mit der Datei geladener Schlüssel schafft kein unabhängiges Vertrauen. Android behält seinen APK-Signierer; Mac verwendet nicht notarisierte Ad-hoc-Signierung; Windows selbstsigniertes Authenticode ohne öffentliche CA; Linux wird durch die signierten Listen abgedeckt.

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

Eingeschränkte native IPC, CSP, Konfigurationsprüfung und ein getrennter Berechtigungshelfer begrenzen Zugriffe. Komponenten werden über TLS und offizielle SHA-256-Werte geprüft; Betriebssystem und Upstream bleiben Vertrauensgrundlagen. Quellcode und Signaturen verhindern nicht jede Änderung oder Neuverpackung. Kein unabhängiges Sicherheitsaudit. Private Schlüssel werden verschlüsselt außerhalb des Repositorys gespeichert und nicht ausgeliefert.

Der Mac-Helfer gehört root und erlaubt nur feste Start- und Netzwerkwiederherstellungsfunktionen. Er prüft Codesignatur-Hash der laufenden Oberfläche und Benutzerzuordnung, ohne Administratorpasswörter zu speichern. Codeänderungen erfordern ein Helferupdate. Das Löschen der App entfernt diese Berechtigung nicht; beim endgültigen Entfernen muss ein Administrator die folgenden Dateien löschen.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Über einen berechtigten privaten Kanal Betriebssystem, Architektur, App-Version und Fehlercode melden. Keine Passwörter, vollständigen Abonnement-Links, Knotenzugangsdaten oder privaten Schlüssel senden.

[Datenschutz](PRIVACY.md) · [Passenden Download wählen](README.md)
