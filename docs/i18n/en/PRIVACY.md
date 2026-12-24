# Privacy policy

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Independently developed and maintained by **[OpenGodAI (@opengodai)](https://github.com/opengodai)** as a sole developer. Third-party components retain their own copyrights and licenses.

**OpenGodAI FreeVPN 0.1.20** · [Choose your download](README.md)

Effective date: 2026-12-25

## 1. Scope and responsible developer

This policy covers the OpenGodAI FreeVPN client. OpenGodAI (@opengodai) independently maintains the software and handles feedback sent to OpenGodAI@gmail.com. The client is not a node operator and has no account, payment or cloud-sync service.

## 2. Local data and purposes

Node addresses, credentials, subscription URLs, DNS and routing settings establish your selected connections. Language, theme and browser preferences personalize the app. Connection state, address caches and restoration records support operation and safe shutdown. Live counters and test results serve the current session; the VPN layer does not persist browsing, DNS-query or historical traffic logs.

While you are connected, the Statistics page shows the domains or addresses contacted in this session, the rules that matched and the number of connections. This is held only in the memory of your device, is cleared when you disconnect, and is neither written to a file nor sent to anyone.

A backup file is created only when you export one. It is saved where you choose, encrypted with the password you set, and contains node credentials and subscription links. The app neither stores this password nor uploads the file.

## 3. Network requests

The home page reads cached on-device latency only and does not periodically contact a test service. Manual latency refresh and all-node checks initiate tests. Connecting still performs the necessary availability check.

Connecting triggers connectivity verification. Latency, speed and IP diagnostics contact test services when used. Nodes, DNS resolvers, subscription providers, Cloudflare tests, proxycheck.io IP lookups and GitHub downloads may receive source or exit IPs, request times and requested content. Enabled auto-connect, reconnection and subscription schedules trigger their corresponding requests. Node names may be resolved before the tunnel starts. With automatic selection chosen and connected, the client regularly contacts the Cloudflare test service through up to 32 lines of that subscription to compare their latency. While a connection is in use, the client also regularly contacts the Cloudflare test service through the tunnel, and GitHub if there is no answer, to confirm that the line works.

The client includes no advertisements, runtime log recording, telemetry reporting or promotional content. The public rule data named by custom rules is downloaded only when you import, update or switch on those rules. This happens only while you are disconnected and goes directly to the server named in the rules, which receives your IP address, the time and the file requested. The rule cache stores public datasets and source-verification information, not browsing or usage history. A complete configuration from a provider can contain checks of its own: while you are connected, its lines regularly contact the address the provider set. Necessary configuration, network-recovery state and short-lived measurements are processed on device.

## 4. Permissions and browser data

VPN, notification and background permissions support tunnels and status. Files, clipboard, camera and gallery support imports or scans you initiate; this does not upload their contents to the developer. Websites in the virtual browser may create cookies, caches and site storage. Desktop browser data may persist locally; Android cleans its session on closure. Browser data is outside the VPN no-access-log scope and should be cleared using browser and website controls.

## 5. Information received by the developer

There are no ads or usage telemetry. Credentials, subscriptions, browsing activity and diagnostic results are not automatically sent to the developer. Email or GitHub feedback supplies your contact details and whatever you submit, used to handle that request. Remove passwords, subscription tokens and private keys first.

## 6. Retention and deletion

Settings remain until changed or deleted. Runtime data is cleared after its operation; necessary restoration state remains until network restoration finishes. Removing a node does not erase browser data, exports, backups or emails. Uninstalling may leave app data and system secure storage: disconnect and restore networking before using system/browser controls to remove it. Support correspondence is deleted when no longer needed after resolution, except where retention is legally required.

## 7. Choices and rights

Choose providers, edit/delete nodes and subscriptions, disable schedules, revoke optional permissions or stop using the app. Under applicable law, email requests to access, correct or delete feedback actually held by the developer. The developer cannot access unsent device data. You may complain to the applicable data protection authority.

## 8. Third parties and international processing

Node, DNS, subscription and website providers process data independently and may operate abroad; the client cannot promise their logging or sharing practices. Policies: [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/), [Google email services](https://policies.google.com/privacy). Other services follow your chosen provider's policy. With a final exit, traffic passes through the providers of both nodes.

## 9. Changes

Updates carry an effective date and accompany the repository and installers. New purposes or legally required notices/authorizations must be addressed before processing changes; a generic continued-use statement does not replace legally required consent.


Contact email: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Security and verification](SECURITY.md) · [Terms of use](TERMS.md) · [Developer statement](AUTHORS.md)
