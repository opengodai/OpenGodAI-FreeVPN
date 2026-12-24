<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

Un client VPN pour plusieurs appareils, disponible en neuf langues.

**0.1.20** · [Choisir un téléchargement](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

Les programmes d’installation, les sources correspondantes et les fichiers de vérification se trouvent sur la page des publications GitHub.

## Fonctionnalités actuelles

Les fonctionnalités dépendent de la version installée et du système.

- Connexion : gestion commune des nœuds et abonnements, importation, recherche et groupes. Actualisez tous les abonnements d’un seul geste ou à intervalles réguliers. Sur ordinateur, mesurez la latence de tous les nœuds en un clic. Un second nœud peut servir de sortie finale.
- Statistiques : débit, trafic par ligne, règles appliquées et domaines contactés pendant la session, conservés uniquement en mémoire et effacés à la déconnexion.
- Espace de travail : diagnostics réseau et navigateur virtuel.
- Paramètres : réseau, DNS, routage, thèmes et neuf langues ; informations, mises à jour et confidentialité regroupées. Les données peuvent être sauvegardées dans un fichier chiffré par mot de passe puis restaurées.
- Les drapeaux nationaux et régionaux gardent leurs proportions originales. Déplacez l’œuf ou la colombe sans déclencher de connexion.
- Changez de nœud depuis la zone de notification ; le vert indique que la connexion du nœud actuel a été vérifiée.

## Choisir un téléchargement

| Système | Processeur | Version | Paquet |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.20 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.20 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.20 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.20 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Vérifiez le système, le processeur et les versions requises avant l’installation.

## Installation et mise à jour

**macOS:** macOS 13.0+ · Ouvrez le DMG ou décompressez le ZIP, puis placez l’application dans Applications.

**Android:** Android 8.0+ · Installez l’APK ARM64 et suivez les instructions du système pour l’installation et l’autorisation VPN. Les versions 0.1.16 et ultérieures se mettent à jour directement. Les versions 0.1.15 et antérieures utilisaient une autre signature : exportez la configuration, désinstallez, puis réinstallez.

**Windows:** Choisissez le programme x64 ou ARM64 adapté à votre appareil et suivez les étapes d’installation.

**Linux:** Choisissez une seule commande ci-dessous selon votre distribution et votre processeur. Un bureau graphique et les dépendances déclarées sont nécessaires.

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

## Se connecter

1. Importez vos propres nœuds ou des nœuds autorisés, ou ajoutez un lien d’abonnement fourni par votre prestataire.
2. Choisir un nœud lance la connexion. Touchez l’œuf ou la colombe pour connecter ou déconnecter ; changer de nœud provoque une reconnexion.
3. Le retour système Android traite d’abord le clavier, les boîtes de dialogue et les modifications non enregistrées. Depuis l’accueil, il place l’application en arrière-plan.

Aucun nœud n’est préinstallé et aucun achat d’abonnement ni paiement n’est intégré. Les tarifs et limites d’appareils dépendent du fournisseur.

## Captures d’écran

0.1.20 · Connexion · Espace de travail · Paramètres

<table><tr><th>Connexion</th><th>Espace de travail</th><th>Paramètres</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Connexion"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Espace de travail"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Paramètres"></td></tr></table>

## Confidentialité

Sans publicité ni télémétrie d’usage. La couche VPN ne conserve pas de journaux de navigation ou DNS ; voir la politique pour les données du navigateur, les requêtes et la suppression.

Chaque appareil conserve les nœuds, abonnements et préférences nécessaires à l’utilisation.

Le traitement des données par les services de nœuds, d’abonnement, DNS et autres services externes relève de leurs politiques de confidentialité.

[Confidentialité](../../../docs/i18n/fr/PRIVACY.md)

## Sources et licence

Le code original du projet est sous AGPL-3.0-only. Les composants tiers conservent leurs licences et mentions. Chaque binaire est accompagné des sources correspondantes, licences et fichiers de vérification.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Sources et licence](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Historique](../../../docs/i18n/fr/CHANGELOG.md)

## Assistance

Écrivez à l’adresse ci-dessous en indiquant système, architecture, version et code d’erreur. N’envoyez ni mot de passe, ni lien d’abonnement complet, ni identifiants de nœud, ni clé privée.

Adresse de contact: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Déclaration du développeur](../../../docs/i18n/fr/AUTHORS.md) · [Conditions d’utilisation](../../../docs/i18n/fr/TERMS.md)
