# Beveiliging en verificatie

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Onafhankelijk ontwikkeld en onderhouden door één ontwikkelaar: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Onderdelen van derden behouden hun eigen auteursrechten en licenties.

Releasebestanden hebben SHA-256-lijsten en Ed25519-OpenPGP-handtekeningen. Controleer de sleutelvingerafdruk via een vertrouwd kanaal en verifieer daarna de hoofd- en aanvullende lijst in de complete releasemap. Een sleutel naast een download schept geen onafhankelijk vertrouwen. Android behoudt zijn APK-ondertekenaar; Mac gebruikt ad-hocondertekening zonder notarisatie; Windows zelfondertekend Authenticode zonder publieke CA; Linux valt onder de ondertekende lijsten.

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

Beperkte native IPC, CSP, configuratievalidatie en een afzonderlijke rechtenhelper begrenzen toegang. Componenten worden via TLS en officiële SHA-256 gecontroleerd; vertrouwen in systeem en upstream blijft nodig. Broncode en handtekeningen voorkomen niet elke wijziging of herverpakking. Geen onafhankelijke beveiligingsaudit. Privésleutels blijven versleuteld buiten de repository en worden niet meegeleverd.

De Mac-helper is eigendom van root en machtigt alleen vaste start- en netwerkherstelfuncties. Hij controleert de codehandtekeninghash van de actieve interface en de gebruiker, zonder beheerderswachtwoord op te slaan. Codewijzigingen vereisen een helperupdate. Verwijderen van de app verwijdert deze machtiging niet; een beheerder moet bij definitief stoppen de volgende onderdelen verwijderen.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Meld via een gemachtigd privékanaal je besturingssysteem, architectuur, app-versie en foutcode. Stuur geen wachtwoorden, volledige abonnementslinks, node-inloggegevens of privésleutels.

[Privacybeleid](PRIVACY.md) · [Kies je download](README.md)
