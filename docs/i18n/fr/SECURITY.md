# Sécurité et vérification

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

Les fichiers publiés disposent de manifestes SHA-256 et de signatures Ed25519 OpenPGP. Vérifiez l’empreinte de la clé par un canal de confiance, puis les manifestes principal et complémentaire dans le répertoire complet. Télécharger une clé avec le programme ne crée pas de confiance indépendante. Android conserve sa signature APK ; Mac utilise une signature ad-hoc non notariée ; Windows une signature Authenticode autosignée sans autorité publique ; Linux est couvert par les manifestes signés.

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

L’application limite les IPC natifs, applique une CSP, valide les configurations et sépare l’assistant privilégié. Les composants sont vérifiés par TLS et SHA-256 officiel ; la confiance dans le système et l’amont reste nécessaire. Sources et signatures ne peuvent empêcher toute modification ou redistribution. Aucun audit indépendant de sécurité n’a été réalisé. Les clés privées sont chiffrées hors du dépôt et ne sont jamais distribuées.

L’assistant Mac appartient à root et n’autorise que les points d’entrée fixes de démarrage et de restauration réseau. Il contrôle le hachage de signature du processus graphique et l’utilisateur appelant, sans mémoriser le mot de passe administrateur. Un changement de code nécessite sa mise à jour. La suppression de l’application ne retire pas cette autorisation ; un administrateur doit supprimer les éléments suivants lors de l’arrêt définitif.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Utilisez un canal privé autorisé et indiquez système, architecture, version et code d’erreur. N’envoyez ni mot de passe, lien d’abonnement complet, identifiant de nœud sensible ou clé privée.

[Confidentialité](PRIVACY.md) · [Choisir un téléchargement](README.md)
