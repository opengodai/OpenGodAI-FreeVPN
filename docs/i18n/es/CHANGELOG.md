# Cambios

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

## 0.1.13 · 2026-11-20

Ampliación de plataformas: Windows ARM64 y RPM Linux ARM64/x64; guías en nueve idiomas, autor único y capturas sincronizados. El Mac instalado y los paquetes existentes no cambian.

| Sistema operativo | Paquete | Alcance de las pruebas |
| --- | --- | --- |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Compilación, firma y arquitectura verificadas; pruebas en equipos Windows reales pendientes. |
| Linux ARM64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB verificado en Ubuntu 24.04; instalación e inicio de RPM comprobados en Fedora 45. Túnel VPN real pendiente de validar. |
| Linux x64 | [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB verificado en Ubuntu 24.04; instalación e inicio de RPM comprobados en Fedora 45. Túnel VPN real pendiente de validar. |

El paquete Mac usa el destino apple-m5 y es común a M5, M5 Pro, M5 Max y M5 Ultra. M5-Max en el nombre identifica el equipo de prueba original; no se han probado físicamente todos los modelos. Otros chips, incluidos M1–M4, quedan fuera de la garantía. No hay paquete Intel Mac ni versión instalable para iOS/iPadOS. Linux ofrece DEB y RPM, sin AppImage; RPM requiere glibc 2.39 o posterior y dependencias como WebKitGTK 4.1, sin garantizar todas las distribuciones RPM.

Los archivos publicados incluyen manifiestos SHA-256 y firmas Ed25519 OpenPGP. Compruebe la huella de la clave mediante un canal fiable y verifique después los manifiestos principal y complementario en el directorio completo. Descargar una clave junto al archivo no establece confianza independiente. Android conserva su firma APK; Mac usa firma ad-hoc sin notarización; Windows Authenticode autofirmado sin CA pública; Linux queda cubierto por los manifiestos firmados.

[Elegir descarga](README.md) · [Política de privacidad](PRIVACY.md) · [Seguridad y verificación](SECURITY.md) · [Código fuente y licencia](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz)
