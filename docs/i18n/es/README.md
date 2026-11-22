<p align="center"><img src="../../../docs/images/logo.png" width="96" alt="OpenGodAI FreeVPN"></p>

# OpenGodAI FreeVPN

[简体中文](../../../docs/i18n/zh-CN/README.md) · [繁體中文](../../../docs/i18n/zh-TW/README.md) · [English](../../../docs/i18n/en/README.md) · [Français](../../../docs/i18n/fr/README.md) · [Deutsch](../../../docs/i18n/de/README.md) · [Nederlands](../../../docs/i18n/nl/README.md) · [Español](../../../docs/i18n/es/README.md) · [Tiếng Việt](../../../docs/i18n/vi/README.md) · [한국어](../../../docs/i18n/ko/README.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

Un cliente VPN para distintos dispositivos, con nueve idiomas de interfaz.

**0.1.16** · [Elegir descarga](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/latest)

El repositorio y las versiones de GitHub son privados. Las descargas requieren una cuenta de GitHub autorizada.

## Funciones actuales

Las funciones dependen de la versión instalada y del sistema.

- Conexión: gestiona nodos y suscripciones juntos, con importación, búsqueda, grupos y medición de latencia de todos los nodos con un clic.
- Panel de trabajo: diagnóstico de red, tráfico en directo y navegador virtual.
- Ajustes: red, DNS, enrutamiento, temas y nueve idiomas; información, actualizaciones y privacidad agrupadas.
- Las banderas de países y regiones conservan sus proporciones originales. Arrastra el huevo o la paloma sin activar una conexión.
- Cambia de nodo desde la bandeja del escritorio; el verde indica que la conexión del nodo actual ha sido verificada.

## Elegir descarga

| Sistema operativo | Procesador | Versión | Paquete |
| --- | --- | --- | --- |
| macOS | Apple Silicon · ARM64 | 0.1.16 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android | ARM64 / arm64-v8a | 0.1.16 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows | x64 / x86_64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows | ARM64 / aarch64 | 0.1.16 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux | x64 / amd64 / x86_64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux | ARM64 / aarch64 | 0.1.16 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.16/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

Comprueba el sistema operativo, el procesador y los requisitos de versión antes de instalar.

## Instalación y actualización

**macOS:** macOS 13.0+ · Abre el DMG o extrae el ZIP y mueve la aplicación a Aplicaciones.

**Android:** Android 8.0+ · Instala el APK ARM64 y sigue las indicaciones del sistema para instalar y autorizar la VPN. Las nuevas compilaciones usan una firma nueva: exporta la configuración antes de desinstalar la aplicación anterior y volver a instalarla.

**Windows:** Elige el instalador x64 o ARM64 de tu dispositivo y sigue los pasos de instalación.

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

### Conexión en macOS

La versión para macOS usa el asistente de red local de OpenGodAI para establecer el túnel y configurar las rutas necesarias. macOS puede solicitar autorización de administrador al instalar o iniciar el asistente por primera vez. Esta conexión no registra un perfil independiente en **Ajustes del Sistema > VPN**, por lo que OpenGodAI no aparecerá en esa lista. Desconecta cualquier otra VPN activa antes de conectarte para evitar conflictos de rutas.

## Conectarse

1. Importe nodos propios o autorizados, o añada un enlace de suscripción de su proveedor.
2. Seleccionar un nodo inicia la conexión. Toque el huevo o la paloma para conectar o desconectar; otro nodo provoca una desconexión y reconexión.
3. Atrás de Android trata primero el teclado, los diálogos y los cambios sin guardar. En la página principal, envía la aplicación al segundo plano.

No hay nodos preinstalados ni compras de membresía o pagos integrados. Las tarifas y los límites de dispositivos dependen del proveedor.

## Capturas de pantalla

0.1.15 · Conexión · Panel de trabajo · Ajustes

<table><tr><th>Conexión</th><th>Panel de trabajo</th><th>Ajustes</th></tr><tr><td><img src="../../../docs/images/connection.png" width="260" alt="Conexión"></td><td><img src="../../../docs/images/workbench.png" width="260" alt="Panel de trabajo"></td><td><img src="../../../docs/images/settings.png" width="260" alt="Ajustes"></td></tr></table>

## Política de privacidad

Sin publicidad ni telemetría de uso. La capa VPN no conserva registros de navegación o DNS; la política explica datos del navegador, solicitudes necesarias y eliminación.

Cada dispositivo conserva los nodos, suscripciones y preferencias necesarios para su uso.

El tratamiento de datos por servicios de nodos, suscripciones, DNS y otros proveedores externos se rige por sus respectivas políticas de privacidad.

[Política de privacidad](../../../docs/i18n/es/PRIVACY.md)

## Código fuente y licencia

El código original del proyecto usa AGPL-3.0-only. Los componentes de terceros conservan sus licencias y avisos. Cada binario incluye el código correspondiente, licencias y archivos de verificación; un repositorio privado no elimina los derechos de los destinatarios.

[AGPL-3.0-only](../../../LICENSE) · [NOTICE](../../../NOTICE) · [Código fuente y licencia](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main) · [Cambios](../../../docs/i18n/es/CHANGELOG.md)

## Comentarios

Use un canal privado autorizado e indique sistema, arquitectura, versión y código de error. No envíe contraseñas, enlaces de suscripción completos, credenciales de nodos ni claves privadas.

Correo de contacto: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI · [Declaración del desarrollador](../../../docs/i18n/es/AUTHORS.md) · [Condiciones de uso](../../../docs/i18n/es/TERMS.md)
