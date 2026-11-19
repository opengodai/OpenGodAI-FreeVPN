<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

Cliente VPN multiplataforma creado con Rust, Tauri, Leptos y Xray-core oficial. La interfaz admite los nueve idiomas indicados aquí.

**0.1.13** · [Elegir descarga](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/tag/v0.1.13)

El repositorio y las versiones de GitHub son privados. Las descargas requieren una cuenta de GitHub autorizada.

## Elegir descarga

| Sistema operativo | Procesador | Paquete | Alcance de las pruebas |
| --- | --- | --- | --- |
| macOS | M5 / M5 Pro / M5 Max / M5 Ultra · ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-macOS-M5-Max.zip) | Compatible con el conjunto de instrucciones de la familia M5; conexiones reales probadas en M5 Max. |
| Android | ARM64 / arm64-v8a | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Android-arm64.apk) | Mínimo declarado: Android 7.0 con sistema ARM64 de 64 bits. Pruebas en emulador superadas; validación física pendiente. |
| Windows | x64 / x86_64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-x64-setup.exe) | Compilación, firma y arquitectura verificadas; pruebas en equipos Windows reales pendientes. |
| Windows | ARM64 / aarch64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) | Compilación, firma y arquitectura verificadas; pruebas en equipos Windows reales pendientes. |
| Linux | x64 / amd64 / x86_64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-x64.rpm) | DEB verificado en Ubuntu 24.04; instalación e inicio de RPM comprobados en Fedora 45. Túnel VPN real pendiente de validar. |
| Linux | ARM64 / aarch64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Linux-arm64.rpm) | DEB verificado en Ubuntu 24.04; instalación e inicio de RPM comprobados en Fedora 45. Túnel VPN real pendiente de validar. |

El paquete Mac usa el destino apple-m5 y es común a M5, M5 Pro, M5 Max y M5 Ultra. M5-Max en el nombre identifica el equipo de prueba original; no se han probado físicamente todos los modelos. Otros chips, incluidos M1–M4, quedan fuera de la garantía. No hay paquete Intel Mac ni versión instalable para iOS/iPadOS. Linux ofrece DEB y RPM, sin AppImage; RPM requiere glibc 2.39 o posterior y dependencias como WebKitGTK 4.1, sin garantizar todas las distribuciones RPM.

[Apple M5 Pro / M5 Max](https://www.apple.com/newsroom/2026/03/apple-debuts-m5-pro-and-m5-max-to-supercharge-the-most-demanding-pro-workflows/) · [Apple M5 Ultra](https://www.apple.com/mac-studio/) · [LLVM apple-m5](https://github.com/llvm/llvm-project/blob/main/llvm/lib/TargetParser/Host.cpp)

## Instalación y actualización

**macOS:** Abra el DMG o descomprima el ZIP y coloque la aplicación en Aplicaciones. La primera instalación o un cambio de código requiere autorizar el asistente VPN restringido; las conexiones habituales dejan de pedir la contraseña repetidamente. La firma actual no está notarizada y pueden aparecer avisos del sistema.

**Android:** Instale el APK ARM64 y autorice el origen de instalación y el permiso VPN. Actualice con el mismo identificador de aplicación y una firma compatible; evite desinstalar o borrar los datos antes.

**Windows:** Elija el instalador x64 o ARM64. El certificado local autofirmado puede provocar avisos de SmartScreen o de permisos.

**Linux:** Elija un solo comando según su distribución y procesador. Se necesita un escritorio gráfico y las dependencias declaradas.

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

## Conectarse

1. Importe nodos propios o autorizados en el área de trabajo, o añada un enlace de suscripción.
2. Seleccionar un nodo inicia la conexión. Toque el huevo o la paloma para conectar o desconectar; otro nodo provoca una desconexión y reconexión.
3. Atrás de Android trata primero el teclado, los diálogos y los cambios sin guardar. En la página principal, envía la aplicación al segundo plano.

No hay nodos preinstalados ni compras de membresía o pagos integrados. Las tarifas y los límites de dispositivos dependen del proveedor.

## Capturas de pantalla

Inicio nativo de Linux ARM64 y pantallas de nodos y actualización en emulador Android de las pruebas 0.1.13. Interfaz en chino simplificado, sin datos de clientes. No acreditan pruebas en Windows u otros dispositivos.

![Linux ARM64](../../../docs/images/linux-arm64-home.png)

<p><img src="../../../docs/images/android-nodes.png" width="300" alt="Capturas de pantalla · Android"> <img src="../../../docs/images/android-updates.png" width="300" alt="Capturas de pantalla · Android"></p>

## Política de privacidad

Sin anuncios, SDK publicitarios, telemetría de uso ni envío automático de fallos. No se guardan historiales de navegación, DNS, registros del motor, eventos de conexión ni sesiones de tráfico. Los registros están desactivados; contadores y gráfico limitado permanecen en memoria y se borran al desconectar.

Se conservan configuraciones importadas, suscripciones, preferencias, claves y estado necesario para restaurar la red. Las actualizaciones eliminan registros antiguos conocidos, sin garantizar el borrado de SSD o copias de seguridad. Cada dispositivo guarda su configuración.

Suscripciones, DNS, nodos VPN, verificaciones, diagnósticos y actualizaciones contactan con sus respectivos servicios. El sistema y los proveedores externos tienen políticas propias. Esta implementación no cuenta con auditoría independiente de ausencia de registros. Las cuentas, pedidos y pagos externos siguen las políticas de sus proveedores.

[Política de privacidad](../../../docs/i18n/es/PRIVACY.md)

## Seguridad y verificación

Los archivos publicados incluyen manifiestos SHA-256 y firmas Ed25519 OpenPGP. Compruebe la huella de la clave mediante un canal fiable y verifique después los manifiestos principal y complementario en el directorio completo. Descargar una clave junto al archivo no establece confianza independiente. Android conserva su firma APK; Mac usa firma ad-hoc sin notarización; Windows Authenticode autofirmado sin CA pública; Linux queda cubierto por los manifiestos firmados.

La aplicación limita IPC nativo, usa CSP, valida configuraciones y separa el asistente privilegiado. Los componentes se verifican mediante TLS y SHA-256 oficiales; sigue siendo necesaria la confianza en sistema y proveedores originales. Código y firmas no impiden toda modificación o redistribución. Sin auditoría independiente de seguridad. Las claves privadas se cifran fuera del repositorio y nunca se distribuyen.

[Seguridad y verificación](../../../docs/i18n/es/SECURITY.md)

## Código fuente y licencia

Los cambios originales desde 0.1.12 usan AGPL-3.0-only, respetando derechos MIT previos y avisos de terceros. Cada binario debe entregarse con su código correspondiente, licencias y archivos de verificación. Un repositorio privado no elimina los derechos de código abierto de los destinatarios.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Código fuente y licencia](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.13/OpenGodAI-FreeVPN-Source-0.1.13-platforms.tar.gz) · [Cambios](../../../docs/i18n/es/CHANGELOG.md)

## Comentarios

Use un canal privado autorizado e indique sistema, arquitectura, versión y código de error. No envíe contraseñas, enlaces de suscripción completos, credenciales de nodos ni claves privadas.

[Guía de compilación y desarrollo](../../../docs/DEVELOPMENT.md)
