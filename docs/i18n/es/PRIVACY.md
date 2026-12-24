# Política de privacidad

[简体中文](../../../docs/i18n/zh-CN/PRIVACY.md) · [繁體中文](../../../docs/i18n/zh-TW/PRIVACY.md) · [English](../../../docs/i18n/en/PRIVACY.md) · [Français](../../../docs/i18n/fr/PRIVACY.md) · [Deutsch](../../../docs/i18n/de/PRIVACY.md) · [Nederlands](../../../docs/i18n/nl/PRIVACY.md) · [Español](../../../docs/i18n/es/PRIVACY.md) · [Tiếng Việt](../../../docs/i18n/vi/PRIVACY.md) · [한국어](../../../docs/i18n/ko/PRIVACY.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

**OpenGodAI FreeVPN 0.1.20** · [Elegir descarga](README.md)

Fecha de entrada en vigor: 2026-12-25

## 1. Alcance y responsable

Esta política cubre el cliente OpenGodAI FreeVPN. OpenGodAI (@opengodai) mantiene el software de forma independiente y atiende mensajes en OpenGodAI@gmail.com. El cliente no opera nodos ni ofrece cuentas, pagos o sincronización en la nube.

## 2. Datos locales y finalidad

Direcciones, credenciales, enlaces de suscripción, DNS y rutas permiten las conexiones elegidas. Idioma, tema y preferencias del navegador personalizan la aplicación. Estado, caché de direcciones y datos de restauración permiten funcionar y cerrar con seguridad. Contadores y resultados corresponden a la sesión; la capa VPN no guarda registros de navegación, consultas DNS o tráfico histórico.

Durante la conexión, la página Estadísticas muestra los dominios o direcciones contactados en esta sesión, las reglas aplicadas y el número de conexiones. Estos datos permanecen solo en la memoria del dispositivo, se borran al desconectar y no se guardan en archivos ni se envían a nadie.

El archivo de copia solo se crea cuando usted lo exporta. Se guarda donde elija, cifrado con su contraseña, y contiene credenciales de nodos y enlaces de suscripción. La aplicación no guarda esa contraseña ni sube el archivo.

## 3. Solicitudes de red

La página principal solo lee la latencia local en caché y no contacta periódicamente con un servicio de prueba. La actualización manual o la comprobación de todos los nodos inicia las mediciones. Al conectar se mantiene la comprobación necesaria de disponibilidad.

Conectar inicia una verificación de conectividad. Las pruebas de latencia, velocidad e IP contactan servicios de diagnóstico. Nodos, DNS, suscripciones, pruebas Cloudflare, consultas IP proxycheck.io y descargas GitHub pueden recibir IP de origen/salida, hora y contenido solicitado. La conexión automática, reconexión y suscripciones programadas habilitadas generan sus solicitudes. Un nombre de nodo puede resolverse antes del túnel. Con la selección automática elegida y conectada, el cliente contacta periódicamente con el servicio de prueba de Cloudflare a través de un máximo de 32 conexiones de esa suscripción para comparar su latencia. Mientras se usa una conexión, el cliente también contacta periódicamente a través del túnel con el servicio de prueba de Cloudflare y, si no hay respuesta, con GitHub, para confirmar que la línea funciona.

El cliente no incluye anuncios, registros de ejecución, telemetría ni contenido promocional. Los datos públicos de reglas solo se descargan cuando usted importa, actualiza o vuelve a activar reglas propias. Esto ocurre solo sin conexión VPN y directamente desde el servidor indicado en las reglas, que recibe su dirección IP, la hora y el archivo solicitado. La caché almacena esos datos y su verificación, sin historial de navegación o uso. Una configuración completa de un proveedor puede incluir sus propias comprobaciones: durante la conexión, sus líneas contactan periódicamente con la dirección que fijó el proveedor. La configuración necesaria, la recuperación de red y las mediciones temporales se procesan en el dispositivo.

## 4. Permisos y navegador

VPN, notificaciones y segundo plano sirven al túnel y al estado. Archivos, portapapeles, cámara y galería sirven a importaciones o escaneos iniciados por ti, sin enviar su contenido al desarrollador. Los sitios del navegador virtual pueden crear cookies, caché y almacenamiento. Los datos del navegador de escritorio pueden persistir localmente; Android limpia al cerrar la sesión. Estos datos quedan fuera del compromiso de no registrar accesos VPN y se eliminan con controles del navegador o sitio.

## 5. Información del desarrollador

No hay publicidad ni telemetría de uso. Credenciales, suscripciones, navegación y diagnósticos no se envían automáticamente al desarrollador. Al escribir por correo o GitHub, facilitas contacto y contenido para atender la solicitud. Elimina antes contraseñas, tokens y claves privadas.

## 6. Conservación y eliminación

Los ajustes permanecen hasta modificarlos o borrarlos. Los datos operativos se limpian al terminar la operación; la restauración necesaria permanece hasta completarse. Borrar un nodo no elimina navegador, exportaciones, copias o correos. Desinstalar puede dejar datos y almacenamiento seguro: desconecta y restaura la red antes de limpiar con herramientas del sistema/navegador. Los mensajes de soporte se eliminan cuando dejan de ser necesarios tras resolver la solicitud, salvo obligación legal.

## 7. Opciones y derechos

Elige proveedores, cambia/elimina nodos y suscripciones, desactiva programas, revoca permisos opcionales o deja de usar el cliente. Según la ley aplicable, solicita por correo acceso, corrección o eliminación de comentarios realmente en poder del desarrollador, que no accede a datos no enviados. Puedes reclamar ante la autoridad de protección competente.

## 8. Terceros y tratamiento internacional

Proveedores de nodos, DNS, suscripciones y sitios tratan datos independientemente, quizá en otros países; el cliente no garantiza sus prácticas. Políticas: [GitHub](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement), [Cloudflare](https://www.cloudflare.com/privacypolicy/), [proxycheck.io](https://proxycheck.io/privacy/) y [Google para correo](https://policies.google.com/privacy). Otros servicios siguen la política del proveedor elegido. Con una salida final, el tráfico pasa por los proveedores de ambos nodos.

## 9. Cambios

Las actualizaciones incluyen fecha de vigencia y acompañan repositorio e instaladores. Los nuevos fines y avisos/autorizaciones legalmente necesarios deben atenderse antes del cambio; continuar usando el cliente no sustituye un consentimiento exigido.


Correo de contacto: [OpenGodAI@gmail.com](mailto:OpenGodAI@gmail.com)

© 2026 OpenGodAI

[Seguridad y verificación](SECURITY.md) · [Condiciones de uso](TERMS.md) · [Declaración del desarrollador](AUTHORS.md)
