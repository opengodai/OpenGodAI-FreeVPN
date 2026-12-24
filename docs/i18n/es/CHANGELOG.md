# Cambios

[简体中文](../../../docs/i18n/zh-CN/CHANGELOG.md) · [繁體中文](../../../docs/i18n/zh-TW/CHANGELOG.md) · [English](../../../docs/i18n/en/CHANGELOG.md) · [Français](../../../docs/i18n/fr/CHANGELOG.md) · [Deutsch](../../../docs/i18n/de/CHANGELOG.md) · [Nederlands](../../../docs/i18n/nl/CHANGELOG.md) · [Español](../../../docs/i18n/es/CHANGELOG.md) · [Tiếng Việt](../../../docs/i18n/vi/CHANGELOG.md) · [한국어](../../../docs/i18n/ko/CHANGELOG.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

© 2026 OpenGodAI · Correo de contacto: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

## Funciones actuales

Las funciones dependen de la versión instalada y del sistema.

- Conexión: gestiona nodos y suscripciones juntos, con importación, búsqueda y grupos. Actualiza todas las suscripciones con un botón o de forma periódica. En la versión de escritorio puedes medir la latencia de todos los nodos con un clic. Un segundo nodo puede servir de salida final.
- Estadísticas: velocidad, tráfico por línea, reglas aplicadas y dominios contactados en la sesión actual, solo en memoria y borrados al desconectar.
- Espacio de trabajo: diagnóstico de red y navegador virtual.
- Ajustes: red, DNS, enrutamiento, temas y nueve idiomas; información, actualizaciones y privacidad agrupadas. Los datos se pueden guardar en un archivo cifrado con contraseña y restaurar.
- Las banderas de países y regiones conservan sus proporciones originales. Arrastra el huevo o la paloma sin activar una conexión.
- Cambia de nodo desde la bandeja del escritorio; el verde indica que la conexión del nodo actual ha sido verificada.

## 0.1.20 · 2026-12-25

0.1.20 incluye todo lo nuevo desde 0.1.18:

- Salida final: elige un segundo nodo como salida. El tráfico va primero al nodo elegido y llega a los sitios desde la salida final.
- Copia y restauración: guarda nodos, suscripciones, ajustes y reglas de enrutamiento en un archivo cifrado con contraseña y restáuralo en otro dispositivo.
- Estadísticas: velocidad, tráfico por línea, reglas aplicadas y dominios contactados en la sesión actual, solo en memoria y borrados al desconectar.
- Reglas de enrutamiento: añade regiones con conexión directa (China continental, Irán, Rusia). Los datos geográficos importados se pueden actualizar, con progreso y cancelación.
- Selección automática: las suscripciones por enlaces con varias líneas tienen una entrada con este nombre en la lista de nodos. Elígela para usar la línea con menor latencia y ver cuál está en uso. En una suscripción existente aparece tras una actualización.
- Actualización de suscripciones: actualiza todas las suscripciones con un botón o fija la misma frecuencia automática para todas (en Android, con la aplicación abierta). También puedes añadir y actualizar suscripciones durante la conexión.
- Conexiones más estables: se avisa cuando una línea deja de responder y la conexión se recupera sola con la reconexión o la selección automática.
- Corregido: actualizaciones de suscripción en Android que fallaban o no terminaban en algunas redes; el bloqueo de red de macOS que no arrancaba; pérdida de precisión numérica al exportar JSON; una línea elegida que cambiaba tras actualizar la suscripción.
- Interfaz: icono con fondo negro, la configuración automática del proveedor encabeza la lista de nodos, errores legibles en nueve idiomas, ajustes y vista móvil renovados.

| Sistema operativo | Paquete |
| --- | --- |
| macOS ARM64 | [DMG](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.dmg) · [ZIP](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-macOS-arm64.zip) |
| Android ARM64 | [APK](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Android-arm64.apk) |
| Windows x64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-x64-setup.exe) |
| Windows ARM64 | [EXE](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Windows-arm64-setup.exe) |
| Linux x64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-x64.rpm) |
| Linux ARM64 | [DEB](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.deb) · [RPM](https://github.com/opengodai/OpenGodAI-FreeVPN/releases/download/v0.1.20/OpenGodAI-FreeVPN-Linux-arm64.rpm) |

[Elegir descarga](README.md) · [Política de privacidad](PRIVACY.md) · [Seguridad y verificación](SECURITY.md) · [Código fuente y licencia](https://github.com/opengodai/OpenGodAI-FreeVPN/tree/main)
