# Historique

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

## 0.1.13 · 2026-11-20

Complément de plateformes : ajout de Windows ARM64 et de RPM Linux ARM64/x64 ; synchronisation des guides en neuf langues, du crédit d’auteur unique et des captures. Le Mac installé et les paquets existants restent inchangés.

| Système | Paquet | Portée des vérifications |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Construction, signature et architecture vérifiées ; validation sur Windows réel en attente. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB vérifié sous Ubuntu 24.04 ; installation et démarrage du RPM vérifiés sous Fedora 45. Tunnel VPN réel à valider. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB vérifié sous Ubuntu 24.04 ; installation et démarrage du RPM vérifiés sous Fedora 45. Tunnel VPN réel à valider. |

Le paquet Mac cible apple-m5 et est commun aux M5, M5 Pro, M5 Max et M5 Ultra. M5-Max dans le nom désigne la machine de test initiale ; tous les modèles n’ont pas été testés physiquement. Les autres puces, dont M1 à M4, ne bénéficient pas de cette garantie. Aucun paquet Intel Mac. Aucune version installable iOS/iPadOS. Linux propose DEB et RPM, sans AppImage ; le RPM nécessite glibc 2.39 ou ultérieure et notamment WebKitGTK 4.1, sans validation sur toutes les distributions RPM.

Les fichiers publiés disposent de manifestes SHA-256 et de signatures Ed25519 OpenPGP. Vérifiez l’empreinte de la clé par un canal de confiance, puis les manifestes principal et complémentaire dans le répertoire complet. Télécharger une clé avec le programme ne crée pas de confiance indépendante. Android conserve sa signature APK ; Mac utilise une signature ad-hoc non notariée ; Windows une signature Authenticode autosignée sans autorité publique ; Linux est couvert par les manifestes signés.

[Choisir un téléchargement](README.md) · [Confidentialité](PRIVACY.md) · [Sécurité et vérification](SECURITY.md) · [Sources et licence](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)
