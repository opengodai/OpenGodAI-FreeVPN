<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Onafhankelijk ontwikkeld en onderhouden door één ontwikkelaar: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Onderdelen van derden behouden hun eigen auteursrechten en licenties.

Een VPN-client voor verschillende apparaten, met negen interfacetalen.

**0.1.16** · [Kies je download](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

De repository en GitHub-releases zijn privé. Downloaden vereist een gemachtigd GitHub-account.

## Huidige functies

Functies hangen af van de geïnstalleerde versie en platformondersteuning.

- Verbinding: nodes en abonnementen samen beheren, met importeren, zoeken, groepen en latentiecontrole van alle nodes met één klik.
- Werkruimte: netwerkdiagnose, live verkeer en een virtuele browser.
- Instellingen: netwerk, DNS, routering, thema’s en negen talen; productinformatie, updates en privacy staan bij elkaar.
- Land- en regiovlaggen behouden hun oorspronkelijke verhoudingen. Sleep het ei of de duif zonder een verbinding te starten.
- Wissel van node via het systeemvak; groen betekent dat de verbinding van de huidige node is geverifieerd.

## Kies je download

| Besturingssysteem | Processor | Versie | Installatiepakket |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Controleer voor installatie het besturingssysteem, de processor en de versievereisten.

## Installeren en bijwerken

**macOS:** macOS 13.0+ · Open de DMG of pak de ZIP uit en verplaats de app naar Programma’s.

**Android:** Android 8.0+ · Installeer de ARM64-APK en volg de systeemmeldingen voor installatie en VPN-toestemming. Nieuwe builds gebruiken een nieuwe ondertekening: exporteer de configuratie voordat u de oude app verwijdert en opnieuw installeert.

**Windows:** Kies het x64- of ARM64-installatieprogramma voor je apparaat en volg de installatiestappen.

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

### macOS-verbinding

De macOS-versie gebruikt de lokale netwerkassistent van OpenGodAI om de tunnel op te zetten en de benodigde routes in te stellen. macOS kan om beheerdersmachtiging vragen wanneer de assistent wordt geïnstalleerd of voor het eerst wordt gestart. Er wordt geen afzonderlijk profiel toegevoegd aan **Systeeminstellingen > VPN**; OpenGodAI verschijnt daarom niet in die lijst. Verbreek eerst andere actieve VPN-verbindingen om routeringsconflicten te voorkomen.

## Verbinding maken

1. Importeer eigen of toegestane nodes of voeg een abonnementslink van je aanbieder toe.
2. Een node selecteren maakt verbinding. Tik op het ei of de duif om te verbinden of te verbreken; een andere node selecteren verbreekt en herstelt de verbinding.
3. Android Terug verwerkt eerst het toetsenbord, vensters en niet-opgeslagen wijzigingen en gaat daarna een pagina terug. Op de startpagina gaat de app naar de achtergrond.

Er zijn geen vooraf ingestelde nodes en geen ingebouwde aankoop- of betaalfunctie. Prijzen en apparaatlimieten zijn afhankelijk van de aanbieder.

## Schermafbeeldingen

0.1.15 · Verbinding · Werkruimte · Instellingen

<table><tr><th>Verbinding</th><th>Werkruimte</th><th>Instellingen</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Verbinding"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Werkruimte"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Instellingen"></td></tr></table>

## Privacybeleid

Geen advertenties of gebruikstelemetrie. De VPN-laag bewaart geen surf- of DNS-logboeken; het privacybeleid beschrijft browsergegevens, noodzakelijke verzoeken en verwijdering.

Elk apparaat bewaart de nodes, abonnementen en voorkeuren die nodig zijn voor gebruik.

Voor gegevensverwerking door node-, abonnements-, DNS- en andere externe diensten gelden de privacyvoorwaarden van de betreffende aanbieders.

[Privacybeleid](../../../docs/i18n/nl/PRIVACY.md)

## Broncode en licentie

De oorspronkelijke projectcode valt onder AGPL-3.0-only. Onderdelen van derden behouden hun eigen licenties en vermeldingen. Lever broncode, licenties en verificatiebestanden bij elk pakket; een privérepository neemt de rechten van ontvangers niet weg.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Broncode en licentie](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Wijzigingen](../../../docs/i18n/nl/CHANGELOG.md)

## Feedback

Meld via een gemachtigd privékanaal je besturingssysteem, architectuur, app-versie en foutcode. Stuur geen wachtwoorden, volledige abonnementslinks, node-inloggegevens of privésleutels.

Contactadres: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Verklaring van de ontwikkelaar](../../../docs/i18n/nl/AUTHORS.md) · [Gebruiksvoorwaarden](../../../docs/i18n/nl/TERMS.md)
