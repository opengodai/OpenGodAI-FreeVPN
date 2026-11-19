# Seguridad y verificación

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

Desarrollado y mantenido de forma independiente por una sola persona: **[OpenGodAI (@opengodai)](https://github.com/opengodai)**. Los componentes de terceros conservan sus derechos y licencias.

Los archivos publicados incluyen manifiestos SHA-256 y firmas Ed25519 OpenPGP. Compruebe la huella de la clave mediante un canal fiable y verifique después los manifiestos principal y complementario en el directorio completo. Descargar una clave junto al archivo no establece confianza independiente. Android conserva su firma APK; Mac usa firma ad-hoc sin notarización; Windows Authenticode autofirmado sin CA pública; Linux queda cubierto por los manifiestos firmados.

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

La aplicación limita IPC nativo, usa CSP, valida configuraciones y separa el asistente privilegiado. Los componentes se verifican mediante TLS y SHA-256 oficiales; sigue siendo necesaria la confianza en sistema y proveedores originales. Código y firmas no impiden toda modificación o redistribución. Sin auditoría independiente de seguridad. Las claves privadas se cifran fuera del repositorio y nunca se distribuyen.

El asistente Mac pertenece a root y solo autoriza entradas fijas de inicio y restauración de red. Comprueba el hash de la firma del proceso gráfico y el usuario, sin guardar la contraseña de administrador. Los cambios de código requieren actualizarlo. Borrar la aplicación no retira esta autorización; un administrador debe eliminar los siguientes elementos al dejar de usarla.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

Use un canal privado autorizado e indique sistema, arquitectura, versión y código de error. No envíe contraseñas, enlaces de suscripción completos, credenciales de nodos ni claves privadas.

[Política de privacidad](PRIVACY.md) · [Elegir descarga](README.md)
