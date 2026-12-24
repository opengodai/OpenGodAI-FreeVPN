# Historique

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

© 2026 OpenGodAI · Adresse de contact: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## Fonctionnalités actuelles

Les fonctionnalités dépendent de la version installée et du système.

- Connexion : gestion commune des nœuds et abonnements, importation, recherche et groupes. Actualisez tous les abonnements d’un seul geste ou à intervalles réguliers. Sur ordinateur, mesurez la latence de tous les nœuds en un clic. Un second nœud peut servir de sortie finale.
- Statistiques : débit, trafic par ligne, règles appliquées et domaines contactés pendant la session, conservés uniquement en mémoire et effacés à la déconnexion.
- Espace de travail : diagnostics réseau et navigateur virtuel.
- Paramètres : réseau, DNS, routage, thèmes et neuf langues ; informations, mises à jour et confidentialité regroupées. Les données peuvent être sauvegardées dans un fichier chiffré par mot de passe puis restaurées.
- Les drapeaux nationaux et régionaux gardent leurs proportions originales. Déplacez l’œuf ou la colombe sans déclencher de connexion.
- Changez de nœud depuis la zone de notification ; le vert indique que la connexion du nœud actuel a été vérifiée.

## 0.1.20 · 2026-12-25

0.1.20 contient toutes les nouveautés depuis 0.1.18 :

- Sortie finale : choisissez un second nœud comme sortie. Le trafic passe d’abord par le nœud sélectionné, puis atteint les sites depuis la sortie finale.
- Sauvegarde et restauration : enregistrez nœuds, abonnements, paramètres et règles de routage dans un fichier chiffré par mot de passe, restaurable sur un autre appareil.
- Statistiques : débit, trafic par ligne, règles appliquées et domaines contactés pendant la session, conservés uniquement en mémoire et effacés à la déconnexion.
- Règles de routage : ajoutez des régions en connexion directe (Chine continentale, Iran, Russie). Les données géographiques importées peuvent être mises à jour, avec progression et annulation.
- Sélection automatique : les abonnements par liens comportant plusieurs lignes ont une entrée de ce nom dans la liste des nœuds. Choisissez-la pour utiliser la ligne la plus rapide et voir laquelle est utilisée. Un abonnement existant l’affiche après une mise à jour.
- Mise à jour des abonnements : actualisez tous les abonnements d’un seul geste ou définissez une fréquence automatique commune (sur Android, lorsque l’application est ouverte). Vous pouvez aussi ajouter et actualiser des abonnements pendant la connexion.
- Connexions plus stables : une ligne qui ne répond plus est signalée, et la connexion se rétablit seule avec la reconnexion ou la sélection automatique.
- Corrections : mises à jour d’abonnement Android qui échouaient ou ne finissaient pas sur certains réseaux ; coupe-circuit macOS qui ne démarrait pas ; précision numérique perdue à l’export JSON ; ligne choisie qui changeait après une mise à jour d’abonnement.
- Interface : icône sur fond noir, configuration automatique du fournisseur en tête de liste, erreurs lisibles en neuf langues, paramètres et affichage mobile remaniés.

| Système | Paquet |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[Choisir un téléchargement](README.md) · [Confidentialité](PRIVACY.md) · [Sécurité et vérification](SECURITY.md) · [Sources et licence](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)
