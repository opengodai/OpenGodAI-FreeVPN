<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

Client VPN multiplateforme utilisant Rust, Tauri, Leptos et Xray-core officiel. L’interface prend en charge les neuf langues présentées ici.

**0.1.13** · [Choisir un téléchargement](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

Le dépôt et les publications GitHub sont privés. Le téléchargement nécessite un compte GitHub autorisé.

## Choisir un téléchargement

| Système | Processeur | Paquet | Portée des vérifications |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Compatible avec le jeu d’instructions de la famille M5 ; connexions réelles testées sur M5 Max. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Minimum déclaré : Android 7.0, avec système ARM64 64 bits. Tests sur émulateur réussis ; validation sur appareils physiques en attente. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Construction, signature et architecture vérifiées ; validation sur Windows réel en attente. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Construction, signature et architecture vérifiées ; validation sur Windows réel en attente. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB vérifié sous Ubuntu 24.04 ; installation et démarrage du RPM vérifiés sous Fedora 45. Tunnel VPN réel à valider. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB vérifié sous Ubuntu 24.04 ; installation et démarrage du RPM vérifiés sous Fedora 45. Tunnel VPN réel à valider. |

Le paquet Mac cible apple-m5 et est commun aux M5, M5 Pro, M5 Max et M5 Ultra. M5-Max dans le nom désigne la machine de test initiale ; tous les modèles n’ont pas été testés physiquement. Les autres puces, dont M1 à M4, ne bénéficient pas de cette garantie. Aucun paquet Intel Mac. Aucune version installable iOS/iPadOS. Linux propose DEB et RPM, sans AppImage ; le RPM nécessite glibc 2.39 ou ultérieure et notamment WebKitGTK 4.1, sans validation sur toutes les distributions RPM.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Installation et mise à jour

**macOS:** Ouvrez le DMG ou décompressez le ZIP et placez l’application dans Applications. La première installation ou une modification du code demande l’autorisation d’installer l’assistant VPN restreint ; les connexions courantes ne redemandent ensuite pas le mot de passe. La signature actuelle n’est pas notariée et des avertissements système peuvent apparaître.

**Android:** Installez l’APK ARM64 et autorisez la source d’installation ainsi que le VPN. Conservez le même identifiant d’application et une signature compatible lors des mises à jour ; évitez une désinstallation ou un effacement préalable.

**Windows:** Choisissez l’installateur x64 ou ARM64. Le certificat local autosigné peut entraîner des messages SmartScreen ou des demandes d’autorisation.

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

1. Importez vos propres nœuds ou des nœuds autorisés dans l’espace de travail, ou ajoutez un lien d’abonnement.
2. Choisir un nœud lance la connexion. Touchez l’œuf ou la colombe pour connecter ou déconnecter ; changer de nœud provoque une reconnexion.
3. Le retour système Android traite d’abord le clavier, les boîtes de dialogue et les modifications non enregistrées. Depuis l’accueil, il place l’application en arrière-plan.

Aucun nœud n’est préinstallé et aucun achat d’abonnement ni paiement n’est intégré. Les tarifs et limites d’appareils dépendent du fournisseur.

## Captures d’écran

Démarrage natif Linux ARM64 et écrans de nœuds/mise à jour sur émulateur Android, issus des tests 0.1.13. Interface en chinois simplifié, sans compte ni nœud client. Ces captures ne valident pas Windows ou d’autres appareils.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Captures d’écran · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Captures d’écran · Android"></p>

## Confidentialité

Sans publicité, SDK publicitaire, télémétrie d’usage ni envoi automatique de rapports de plantage. Aucun historique de navigation, DNS, journaux du moteur, événements de connexion ou sessions de trafic n’est conservé. La journalisation est désactivée ; les compteurs et le graphique limité restent en mémoire et sont effacés à la déconnexion.

Les configurations importées, abonnements, préférences, clés de sécurité et états nécessaires à la restauration réseau sont conservés. Les mises à jour suppriment les anciens journaux connus, sans garantir leur effacement des SSD ou sauvegardes. Chaque appareil conserve sa configuration.

Abonnements, DNS, nœuds VPN, vérifications, diagnostics et mises à jour contactent leurs services respectifs. Le système et les fournisseurs externes ont leurs propres politiques. Cette implémentation n’a pas fait l’objet d’un audit indépendant d’absence de journaux. Les comptes, commandes et paiements externes suivent les politiques de leurs fournisseurs.

[Confidentialité](../../../docs/i18n/fr/PRIVACY.md)

## Sécurité et vérification

Les fichiers publiés disposent de manifestes SHA-256 et de signatures Ed25519 OpenPGP. Vérifiez l’empreinte de la clé par un canal de confiance, puis les manifestes principal et complémentaire dans le répertoire complet. Télécharger une clé avec le programme ne crée pas de confiance indépendante. Android conserve sa signature APK ; Mac utilise une signature ad-hoc non notariée ; Windows une signature Authenticode autosignée sans autorité publique ; Linux est couvert par les manifestes signés.

L’application limite les IPC natifs, applique une CSP, valide les configurations et sépare l’assistant privilégié. Les composants sont vérifiés par TLS et SHA-256 officiel ; la confiance dans le système et l’amont reste nécessaire. Sources et signatures ne peuvent empêcher toute modification ou redistribution. Aucun audit indépendant de sécurité n’a été réalisé. Les clés privées sont chiffrées hors du dépôt et ne sont jamais distribuées.

[Sécurité et vérification](../../../docs/i18n/fr/SECURITY.md)

## Sources et licence

Les modifications originales depuis 0.1.12 utilisent AGPL-3.0-only, avec maintien des droits MIT antérieurs et des mentions tierces. Fournissez les sources correspondantes, licences et fichiers de vérification avec chaque binaire. Le caractère privé du dépôt ne supprime pas les droits des destinataires.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Sources et licence](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Historique](../../../docs/i18n/fr/CHANGELOG.md)

## Assistance

Utilisez un canal privé autorisé et indiquez système, architecture, version et code d’erreur. N’envoyez ni mot de passe, lien d’abonnement complet, identifiant de nœud sensible ou clé privée.

[Guide de compilation et de développement](../../../docs/DEVELOPMENT.md)
