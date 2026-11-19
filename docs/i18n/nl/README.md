<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Onafhankelijk ontwikkeld en onderhouden door één ontwikkelaar: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Onderdelen van derden behouden hun eigen auteursrechten en licenties.

Een VPN-client voor meerdere platforms, gebouwd met Rust, Tauri, Leptos en de officiële Xray-core. De interface ondersteunt de negen vermelde talen.

**0.1.13** · [Kies je download](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

De repository en GitHub-releases zijn privé. Downloaden vereist een gemachtigd GitHub-account.

## Kies je download

| Besturingssysteem | Processor | Installatiepakket | Verificatiebereik |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Compatibel met de instructieset van de M5-familie; echte verbindingen getest op M5 Max. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Opgegeven minimum: Android 7.0 met een 64-bits ARM64-systeem. Emulatorcontroles geslaagd; fysieke apparaten nog te testen. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Gebouwd, ondertekend en architectuur gecontroleerd; uitvoering op echte Windows-apparaten nog te testen. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Gebouwd, ondertekend en architectuur gecontroleerd; uitvoering op echte Windows-apparaten nog te testen. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB gecontroleerd op Ubuntu 24.04; RPM-installatie en opstarten op Fedora 45. Een echte VPN-tunnel moet nog worden getest. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB gecontroleerd op Ubuntu 24.04; RPM-installatie en opstarten op Fedora 45. Een echte VPN-tunnel moet nog worden getest. |

Het Mac-pakket gebruikt apple-m5 en is gemeenschappelijk voor M5, M5 Pro, M5 Max en M5 Ultra. M5-Max in de bestandsnaam verwijst naar de eerste testmachine; niet ieder model is fysiek getest. Andere chips, waaronder M1–M4, vallen buiten de garantie. Geen Intel Mac-pakket. Geen installeerbare iOS-/iPadOS-release. Linux biedt DEB en RPM zonder AppImage; RPM vereist glibc 2.39 of nieuwer en onder andere WebKitGTK 4.1. Niet elke RPM-distributie is getest.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Installeren en bijwerken

**macOS:** Open de DMG of pak de ZIP uit en zet de app in Programma’s. Bij de eerste installatie of gewijzigde app-code is toestemming voor de beperkte VPN-helper nodig; daarna vragen normale verbindingen niet telkens om een wachtwoord. De huidige handtekening is niet genotariseerd en systeemmeldingen zijn mogelijk.

**Android:** Installeer de ARM64-APK en bevestig de installatiebron en VPN-machtiging. Gebruik bij updates dezelfde app-ID en een compatibele ondertekening; verwijder de app of gegevens niet eerst.

**Windows:** Kies het x64- of ARM64-installatieprogramma. Het lokale zelfondertekende certificaat kan SmartScreen- of toestemmingsmeldingen geven.

**Linux:** Kies één opdracht hieronder die bij je distributie en processor past. Een grafisch bureaublad en de vermelde afhankelijkheden zijn vereist.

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

## Verbinding maken

1. Importeer eigen of toegestane nodes in de werkruimte of voeg een abonnementslink toe.
2. Een node selecteren maakt verbinding. Tik op het ei of de duif om te verbinden of te verbreken; een andere node selecteren verbreekt en herstelt de verbinding.
3. Android Terug verwerkt eerst het toetsenbord, vensters en niet-opgeslagen wijzigingen en gaat daarna een pagina terug. Op de startpagina gaat de app naar de achtergrond.

Er zijn geen vooraf ingestelde nodes en geen ingebouwde aankoop- of betaalfunctie. Prijzen en apparaatlimieten zijn afhankelijk van de aanbieder.

## Schermafbeeldingen

Native Linux ARM64-start en Android-emulatorschermen voor nodes en componentupdates uit de acceptatie van 0.1.13. De interface is Vereenvoudigd Chinees, zonder klantgegevens. Geen bewijs van tests op Windows of andere apparaten.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Schermafbeeldingen · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Schermafbeeldingen · Android"></p>

## Privacybeleid

Geen advertenties, advertentie-SDK’s, gebruikstelemetrie of automatische crashuploads. Geen opgeslagen browser-, DNS-, Xray-log-, verbindings- of verkeerssessiegeschiedenis. Loggen is uitgeschakeld; huidige tellers en een begrensde grafiek blijven in het geheugen en worden bij verbreken gewist.

Geïmporteerde instellingen, abonnementen, voorkeuren, beveiligingssleutels en noodzakelijke netwerkherstelstatus blijven bewaard. Updates verwijderen bekende oude logbestanden, zonder gegarandeerde verwijdering van SSD’s of back-ups. Elk apparaat bewaart zijn eigen configuratie.

Abonnementen, DNS, VPN-nodes, verificatie, diagnostiek en updates benaderen hun eigen diensten. Het besturingssysteem en externe aanbieders hebben eigen privacyregels. Deze implementatie heeft geen onafhankelijke no-logs-audit ondergaan. Externe accounts, bestellingen en betalingen volgen het beleid van hun aanbieders.

[Privacybeleid](../../../docs/i18n/nl/PRIVACY.md)

## Beveiliging en verificatie

Releasebestanden hebben SHA-256-lijsten en Ed25519-OpenPGP-handtekeningen. Controleer de sleutelvingerafdruk via een vertrouwd kanaal en verifieer daarna de hoofd- en aanvullende lijst in de complete releasemap. Een sleutel naast een download schept geen onafhankelijk vertrouwen. Android behoudt zijn APK-ondertekenaar; Mac gebruikt ad-hocondertekening zonder notarisatie; Windows zelfondertekend Authenticode zonder publieke CA; Linux valt onder de ondertekende lijsten.

Beperkte native IPC, CSP, configuratievalidatie en een afzonderlijke rechtenhelper begrenzen toegang. Componenten worden via TLS en officiële SHA-256 gecontroleerd; vertrouwen in systeem en upstream blijft nodig. Broncode en handtekeningen voorkomen niet elke wijziging of herverpakking. Geen onafhankelijke beveiligingsaudit. Privésleutels blijven versleuteld buiten de repository en worden niet meegeleverd.

[Beveiliging en verificatie](../../../docs/i18n/nl/SECURITY.md)

## Broncode en licentie

Eigen projectwijzigingen vanaf 0.1.12 gebruiken AGPL-3.0-only; eerdere MIT-rechten en vermeldingen van derden blijven behouden. Lever bij elk installatiepakket de bijbehorende broncode, licenties en verificatiebestanden. Een privérepository neemt de opensourcerechten van ontvangers niet weg.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Broncode en licentie](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Wijzigingen](../../../docs/i18n/nl/CHANGELOG.md)

## Feedback

Meld via een gemachtigd privékanaal je besturingssysteem, architectuur, app-versie en foutcode. Stuur geen wachtwoorden, volledige abonnementslinks, node-inloggegevens of privésleutels.

[Handleiding voor bouwen en ontwikkelen](../../../docs/DEVELOPMENT.md)
