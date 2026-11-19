# 보안 및 검증

[简体中文](../../../docs/i18n/zh-CN/SECURITY.md) · [繁體中文](../../../docs/i18n/zh-TW/SECURITY.md) · [English](../../../docs/i18n/en/SECURITY.md) · [Français](../../../docs/i18n/fr/SECURITY.md) · [Deutsch](../../../docs/i18n/de/SECURITY.md) · [Nederlands](../../../docs/i18n/nl/SECURITY.md) · [Español](../../../docs/i18n/es/SECURITY.md) · [Tiếng Việt](../../../docs/i18n/vi/SECURITY.md) · [한국어](../../../docs/i18n/ko/SECURITY.md)

**[OpenGodAI (@opengodai)](https://github.com/opengodai)**가 혼자 독립적으로 개발하고 유지 관리합니다. 타사 구성 요소의 저작권과 라이선스는 그대로 유지됩니다.

릴리스 파일에는 SHA-256 목록과 Ed25519 OpenPGP 서명이 있습니다. 신뢰할 수 있는 경로로 공개 키 지문을 먼저 확인한 뒤 전체 릴리스 폴더의 기본·추가 목록을 검증하세요. 파일 옆에서 받은 키만으로 독립적인 신뢰가 생기지는 않습니다. Android는 기존 APK 서명, Mac은 미공증 ad-hoc 서명, Windows는 공인 CA가 없는 자체 서명 Authenticode를 사용하며 Linux는 서명된 릴리스 목록으로 검증합니다.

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

제한된 기본 IPC, CSP, 설정 검사 및 별도 권한 도우미를 사용합니다. 구성 요소는 TLS와 공식 SHA-256으로 검사하지만 운영체제와 상위 공급자에 대한 신뢰는 여전히 필요합니다. 소스 공개와 서명으로 모든 수정이나 재패키징을 막을 수는 없습니다. 독립 보안 감사는 완료되지 않았습니다. 개인 키는 저장소 밖에 암호화해 보관하며 배포하지 않습니다.

Mac 도우미는 root 소유이며 고정된 시작·네트워크 복구 진입점만 허용합니다. 실행 중인 UI의 코드 서명 해시와 호출 사용자 소유권을 확인하고 관리자 암호를 저장하지 않습니다. 앱 코드가 바뀌면 도우미 업데이트가 필요합니다. 앱 삭제만으로 권한이 제거되지 않으므로 사용을 중단할 때 관리자가 아래 도우미와 규칙 파일을 삭제해야 합니다.

```text
/Library/PrivilegedHelperTools/OpenGodAI-FreeVPN-Helper.app
/private/etc/sudoers.d/opengodai-freevpn
```

권한이 있는 비공개 경로로 OS, 아키텍처, 앱 버전과 오류 코드를 보내세요. 암호, 전체 구독 링크, 노드 자격 증명이나 개인 키는 보내지 마세요.

[개인정보 처리방침](PRIVACY.md) · [기기에 맞는 다운로드](README.md)
