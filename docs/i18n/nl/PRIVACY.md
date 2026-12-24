# Privacybeleid

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Onafhankelijk ontwikkeld en onderhouden door één ontwikkelaar: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Onderdelen van derden behouden hun eigen auteursrechten en licenties.

**OpenGodAI FreeVPN 0.1.20** · [Kies je download](README.md)

Ingangsdatum: 2026-12-25

## 1. Reikwijdte en verantwoordelijke

Dit beleid geldt voor OpenGodAI FreeVPN. OpenGodAI (@opengodai) onderhoudt de client zelfstandig en behandelt feedback via OpenGodAI@gmail.com. De client beheert geen nodes en biedt geen accounts, betalingen of cloudsynchronisatie.

## 2. Lokale gegevens en doelen

Nodeadressen, inloggegevens, abonnementslinks, DNS en routering dienen de gekozen verbindingen. Taal, thema en browservoorkeuren personaliseren de app. Verbindingsstatus, adrescache en herstelgegevens ondersteunen werking en veilig afsluiten. Tellers en testresultaten gelden voor de sessie; de VPN-laag bewaart geen surf-, DNS-query- of historische verkeerslogboeken.

Tijdens de verbinding toont de pagina Statistieken de domeinen of adressen die in deze sessie zijn benaderd, de toegepaste regels en het aantal verbindingen. Deze gegevens staan alleen in het geheugen van uw apparaat, worden bij het verbreken gewist en worden niet in een bestand opgeslagen of naar iemand verzonden.

Een back-upbestand ontstaat alleen als u het exporteert. Het wordt opgeslagen waar u kiest, versleuteld met uw wachtwoord, en bevat node-inloggegevens en abonnementslinks. De app bewaart dit wachtwoord niet en uploadt het bestand niet.

## 3. Netwerkverzoeken

De startpagina leest alleen lokaal gecachte latentie en neemt niet periodiek contact op met een testdienst. Handmatig vernieuwen of alle nodes testen start metingen. Bij verbinden blijft de noodzakelijke beschikbaarheidscontrole actief.

Verbinden start een bereikbaarheidscontrole. Latentie-, snelheids- en IP-diagnoses benaderen testdiensten. Nodes, DNS, abonnementen, Cloudflare-tests, proxycheck.io-opvragingen en GitHub-downloads kunnen bron-/uitgangs-IP, tijd en opgevraagde inhoud ontvangen. Ingeschakelde automatische verbinding, herverbinding en abonnementsschema’s starten de bijbehorende verzoeken; nodenamen kunnen vóór de tunnel worden opgezocht. Als automatische selectie is gekozen en verbonden, neemt de client regelmatig via maximaal 32 verbindingen van dat abonnement contact op met de Cloudflare-testdienst om de latentie te vergelijken. Tijdens het gebruik van een verbinding neemt de client ook regelmatig via de tunnel contact op met de Cloudflare-testdienst, en bij geen antwoord met GitHub, om te controleren of de lijn werkt.

De client bevat geen advertenties, uitvoerlogboeken, telemetrierapportage of promotionele inhoud. Openbare regelgegevens worden alleen gedownload wanneer u eigen regels importeert, bijwerkt of weer aanzet. Dit gebeurt alleen zonder verbinding en rechtstreeks bij de server die in de regels staat; die ontvangt uw IP-adres, het tijdstip en het gevraagde bestand. De cache bewaart deze gegevens en verificatie-informatie, geen browse- of gebruiksgeschiedenis. Een volledige configuratie van een aanbieder kan eigen controles bevatten: tijdens de verbinding nemen de lijnen daarvan regelmatig contact op met het adres dat de aanbieder heeft ingesteld. Configuratie, netwerkherstel en tijdelijke metingen worden lokaal verwerkt.

## 4. Machtigingen en browsergegevens

VPN-, meldings- en achtergrondrechten dienen tunnel en status. Bestanden, klembord, camera en galerij dienen zelf gestarte import/scans zonder inhoud naar de ontwikkelaar te uploaden. Websites in de virtuele browser kunnen cookies, cache en siteopslag aanmaken. Desktopbrowsergegevens kunnen lokaal blijven; Android ruimt op bij sluiten. Dit valt buiten het VPN-beleid zonder toegangslogboeken en wordt via browser-/sitefuncties verwijderd.

## 5. Gegevens bij de ontwikkelaar

Geen advertenties of gebruikstelemetrie; inloggegevens, abonnementen, surfgedrag en diagnose worden niet automatisch verstuurd. E-mail-/GitHub-feedback bevat contactgegevens en vrijwillig verstrekte inhoud voor afhandeling van het verzoek. Verwijder wachtwoorden, tokens en privésleutels vooraf.

## 6. Bewaren en verwijderen

Instellingen blijven tot wijziging/verwijdering. Uitvoergegevens worden na de bewerking opgeruimd; noodzakelijke herstelstatus blijft tot netwerkherstel klaar is. Een node verwijderen wist geen browsergegevens, exports, back-ups of e-mails. De-installeren kan appgegevens en veilige systeemopslag achterlaten: verbreek eerst de verbinding, herstel het netwerk en gebruik systeem-/browserhulpmiddelen. Supportberichten worden na afhandeling verwijderd zodra niet meer nodig, tenzij wettelijk te bewaren.

## 7. Keuzes en rechten

Kies aanbieders, wijzig/verwijder nodes en abonnementen, schakel schema’s uit, trek optionele rechten in of stop het gebruik. Vraag volgens toepasselijk recht per e-mail inzage, correctie of verwijdering van feedback die de ontwikkelaar werkelijk bezit. Niet-verstuurde apparaatgegevens zijn ontoegankelijk voor de ontwikkelaar. Een klacht bij de bevoegde privacytoezichthouder blijft mogelijk.

## 8. Derden en internationale verwerking

Node-, DNS-, abonnements- en websiteaanbieders verwerken zelfstandig, mogelijk in andere landen; hun beleid wordt niet door de client gegarandeerd. Zie [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/) en [Google voor e-mail](https://policies.google.com/privacy). Andere diensten volgen het beleid van uw aanbieder. Met een laatste uitgang loopt het verkeer via de aanbieders van beide nodes.

## 9. Wijzigingen

Updates vermelden een ingangsdatum en staan bij repository en installaties. Nieuwe doelen en wettelijk vereiste informatie/toestemming worden vóór gewijzigde verwerking geregeld; algemeen doorgebruik vervangt geen vereiste toestemming.


Contactadres: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Beveiliging en verificatie](SECURITY.md) · [Gebruiksvoorwaarden](TERMS.md) · [Verklaring van de ontwikkelaar](AUTHORS.md)
