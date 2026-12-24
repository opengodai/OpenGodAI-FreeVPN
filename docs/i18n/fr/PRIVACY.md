# Confidentialité

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Développé et maintenu de manière indépendante par une seule personne, **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Les composants tiers conservent leurs droits et licences.

**OpenGodAI FreeVPN 0.1.20** · [Choisir un téléchargement](README.md)

Date d’entrée en vigueur: 2026-12-25

## 1. Portée et responsable

Cette politique concerne le client OpenGodAI FreeVPN, maintenu individuellement par OpenGodAI (@opengodai), joignable à OpenGodAI@gmail.com. Le client n’exploite pas de nœuds et ne propose ni compte, ni paiement, ni synchronisation cloud.

## 2. Données locales et finalités

Adresses, identifiants de connexion, abonnements, DNS et routage servent aux connexions choisies. Langue, thème et préférences du navigateur personnalisent l’application. État de connexion, cache d’adresses et données de restauration permettent son fonctionnement et son arrêt sûr. Compteurs et résultats concernent la session ; la couche VPN ne conserve pas de journaux de navigation, de requêtes DNS ou d’historique du trafic.

Pendant la connexion, la page Statistiques affiche les domaines ou adresses contactés pendant la session, les règles appliquées et le nombre de connexions. Ces données restent uniquement dans la mémoire de votre appareil, sont effacées à la déconnexion et ne sont ni enregistrées dans un fichier ni transmises.

Un fichier de sauvegarde n’est créé que lorsque vous l’exportez. Il est enregistré à l’emplacement choisi, chiffré avec votre mot de passe, et contient les identifiants des nœuds et les liens d’abonnement. L’application ne conserve pas ce mot de passe et n’envoie pas le fichier.

## 3. Requêtes réseau

La page d’accueil lit uniquement la latence locale en cache, sans contacter périodiquement un service de test. Une actualisation manuelle ou un test de tous les nœuds déclenche les mesures. La connexion conserve la vérification de disponibilité nécessaire.

Une connexion déclenche une vérification de connectivité. Latence, débit et diagnostic IP sollicitent des services de test. Nœuds, DNS, abonnements, tests Cloudflare, requêtes IP proxycheck.io et téléchargements GitHub peuvent recevoir IP source/de sortie, heure et contenu demandé. Les options de connexion automatique, reconnexion et abonnements programmés déclenchent leurs requêtes ; un nom de nœud peut être résolu avant le tunnel. Lorsque la sélection automatique est choisie et connectée, le client contacte régulièrement le service de test Cloudflare via 32 lignes au maximum de cet abonnement afin de comparer leur latence. Pendant l’utilisation d’une connexion, le client contacte aussi régulièrement le service de test Cloudflare par le tunnel, puis GitHub en l’absence de réponse, pour vérifier que la ligne fonctionne.

Le client ne contient ni publicité, ni journalisation d’exécution, ni télémétrie, ni contenu promotionnel. Les données publiques déclarées par des règles personnalisées ne sont téléchargées que lorsque vous importez, mettez à jour ou réactivez ces règles. Ce téléchargement n’a lieu que hors connexion VPN et s’adresse directement au serveur indiqué dans les règles, qui reçoit votre adresse IP, l’heure et le fichier demandé. Le cache conserve ces données et leur vérification, sans historique de navigation ou d’utilisation. Une configuration complète d’un fournisseur peut comporter ses propres vérifications : pendant la connexion, ses lignes contactent régulièrement l’adresse définie par le fournisseur. La configuration, la récupération réseau et les mesures temporaires sont traitées sur l’appareil.

## 4. Autorisations et navigateur

VPN, notifications et arrière-plan servent au tunnel et à son état ; fichiers, presse-papiers, appareil photo et galerie servent aux imports/scans demandés, sans envoi de leur contenu au développeur. Les sites du navigateur virtuel peuvent créer cookies, cache et stockage. Les données du navigateur de bureau peuvent persister localement ; Android nettoie la session à sa fermeture. Ces données ne relèvent pas de l’absence de journaux VPN et se suppriment avec les outils du navigateur ou du site.

## 5. Données reçues par le développeur

Aucune publicité ni télémétrie d’usage ; identifiants, abonnements, navigation et diagnostics ne sont pas automatiquement envoyés au développeur. Un message électronique ou GitHub transmet vos coordonnées et les éléments fournis pour traiter la demande. Retirez mots de passe, jetons et clés privées.

## 6. Conservation et suppression

Paramètres conservés jusqu’à modification/suppression ; données d’exécution nettoyées après l’opération, état de restauration conservé jusqu’à son achèvement. Supprimer un nœud n’efface pas données du navigateur, exports, sauvegardes ou courriels. La désinstallation peut laisser des données et le stockage sécurisé du système : déconnectez et restaurez le réseau avant de nettoyer avec les outils système/navigateur. Les échanges d’assistance sont supprimés lorsqu’ils ne sont plus nécessaires, sauf obligation légale.

## 7. Choix et droits

Choisissez vos fournisseurs, modifiez/supprimez configurations et abonnements, désactivez les programmes, révoquez les autorisations facultatives ou cessez l’utilisation. Selon la loi applicable, demandez par courriel accès, correction ou suppression des retours réellement détenus par le développeur, qui n’accède pas aux données non envoyées. Vous pouvez saisir l’autorité de protection compétente.

## 8. Tiers et traitement international

Les fournisseurs de nœuds, DNS, abonnements et sites traitent indépendamment les données, éventuellement à l’étranger ; le client ne garantit pas leurs pratiques. Politiques : [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/), [Google pour le courriel](https://policies.google.com/privacy). Pour les autres services, consultez le fournisseur choisi. Avec une sortie finale, le trafic passe par les fournisseurs des deux nœuds.

## 9. Modifications

La date d’effet accompagne les mises à jour du dépôt et des installateurs. Toute nouvelle finalité ou information/autorisation légalement requise doit être traitée avant le changement ; la poursuite générique de l’utilisation ne remplace pas un consentement requis.


Adresse de contact: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Sécurité et vérification](SECURITY.md) · [Conditions d’utilisation](TERMS.md) · [Déclaration du développeur](AUTHORS.md)
